#import bevy_pbr::{
    forward_io::{VertexOutput,FragmentOutput},
    mesh_view_bindings::{lights,view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}
// How wet everything is.
@group(2) @binding(100) var<uniform> weather:vec4<f32>;

fn grain(p:vec3<f32>)->f32 {
    var q=fract(p*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yxz+33.33);
    return fract((q.x+q.y)*q.z);
}
fn cloud(p:vec3<f32>)->f32 {
    let i=floor(p);
    let f=fract(p);
    let u=f*f*(3.-2.*f);
    let a=mix(grain(i),grain(i+vec3<f32>(1.,0.,0.)),u.x);
    let b=mix(grain(i+vec3<f32>(0.,1.,0.)),grain(i+vec3<f32>(1.,1.,0.)),u.x);
    let c=mix(grain(i+vec3<f32>(0.,0.,1.)),grain(i+vec3<f32>(1.,0.,1.)),u.x);
    let d=mix(grain(i+vec3<f32>(0.,1.,1.)),grain(i+vec3<f32>(1.,1.,1.)),u.x);
    return mix(mix(a,b,u.y),mix(c,d,u.y),u.z);
}
// How much of a detail of this size, in metres, still fills a pixel.
fn seen(size:f32,pixel:f32)->f32 {return 1.-smoothstep(0.30,1.05,pixel/size);}
// Bends the light by a height that is known on the surface only.
fn bump(n:vec3<f32>,p:vec3<f32>,h:f32)->vec3<f32> {
    let dx=dpdx(p);
    let dy=dpdy(p);
    let rx=cross(dy,n);
    let ry=cross(n,dx);
    let d=dot(dx,rx);
    let g=sign(d)*(dpdx(h)*rx+dpdy(h)*ry);
    return normalize(max(abs(d),1e-12)*n-g);
}
@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var pbr=pbr_input_from_standard_material(in,front);
    let kind=in.uv_b.y;
    let open=in.color.a;
    let rest=vec3<f32>(in.uv_b.x,in.uv.y,in.uv.x);
    let pixel=length(fwidth(in.world_position.xyz));
    var color=in.color.rgb;
    var rough=0.6;
    var metal=0.;
    var high=0.;
    var sheen=0.;
    var coated=0.;
    let n0=pbr.N;
    let nv=clamp(dot(n0,pbr.V),0.,1.);
    if kind<1.5 {
        // Short hair lies backwards and down, in whorls a hand wide.
        let bare=clamp(kind,0.,1.);
        let whorl=cloud(rest*7.)-0.5;
        let lie=normalize(vec3<f32>(0.10*sign(rest.x),-0.55+0.9*whorl,-0.85));
        let along=dot(rest,lie);
        let q=(rest-lie*along*0.93);
        let a=cloud(q*430.);
        let b=cloud(q*980.+7.);
        let ka=seen(0.0040,pixel);
        let kb=seen(0.0018,pixel);
        let tuft=cloud(q*70.+along*9.);
        high=(0.00016*(a-0.5)*ka+0.00007*(b-0.5)*kb)*(1.-bare);
        color*=1.+(0.26*(a-0.5)*ka+0.20*(b-0.5)*kb+0.10*(tuft-0.5))*(1.-bare);
        // Nobody is the same colour all over.
        color*=0.93+0.14*cloud(rest*4.5+3.);
        let pores=cloud(rest*760.);
        high+=0.00012*(pores-0.5)*bare*seen(0.003,pixel);
        rough=mix(0.47+0.13*tuft,0.50,bare);
        sheen=1.-0.7*bare;
    } else if kind<2.5 {
        // Horn grows downwards, in rings and fine lines.
        let line=cloud(vec3<f32>(rest.x*520.,rest.y*18.,rest.z*520.));
        let ring=cloud(vec3<f32>(3.,rest.y*230.,1.));
        color*=0.80+0.28*line+0.14*ring;
        high=0.0002*(line+ring)*seen(0.004,pixel);
        rough=0.42;
    } else if kind<3.5 {
        // The pupil of a horse lies on its side.
        let a=in.uv_b.x;
        let p=in.uv;
        let pupil=length(p/vec2<f32>(0.46,0.21));
        let rays=cloud(vec3<f32>(atan2(p.y,p.x)*9.,a*5.,2.));
        let iris=mix(vec3<f32>(0.030,0.012,0.004),vec3<f32>(0.066,0.030,0.011),rays)*(1.15-0.6*a);
        color=mix(vec3<f32>(0.004,0.005,0.009),iris,smoothstep(0.86,1.08,pupil));
        color=mix(color,vec3<f32>(0.012,0.008,0.006),smoothstep(0.82,0.98,a));
        rough=0.045;
        coated=1.;
    } else if kind<4.5 {
        // Every lock is many hairs.
        let hair=cloud(vec3<f32>(in.uv.y*900.+in.uv_b.x*700.,in.uv.x*6.,in.uv_b.x*300.));
        let lock=cloud(vec3<f32>(in.uv.y*190.+in.uv_b.x*90.,in.uv.x*2.5,in.uv_b.x*40.));
        let fine=seen(0.003,pixel);
        let broad=seen(0.016,pixel);
        color*=(1.+0.62*(hair-0.5)*fine)*(1.+1.15*(lock-0.5)*broad);
        high=0.00022*hair*fine+0.0016*lock*broad;
        rough=0.40+0.16*hair;
        sheen=0.30;
    } else if kind<5.5 {
        let g=cloud(vec3<f32>(in.uv*330.,1.));
        let worn=cloud(vec3<f32>(in.uv*24.,5.));
        color*=0.80+0.26*worn+0.16*g*seen(0.004,pixel);
        high=0.00022*g*seen(0.004,pixel);
        rough=0.36+0.20*worn;
    } else if kind<6.5 {
        let worn=cloud(vec3<f32>(in.uv*60.,9.));
        metal=1.;
        rough=0.20+0.20*worn;
        color*=0.85+0.25*worn;
    } else {
        // Woven, over and under.
        let t=in.uv*620.;
        let weave=0.5+0.5*sin(t.x)*sin(t.y);
        let k=seen(0.010,pixel);
        color*=1.+0.34*(weave-0.5)*k;
        color*=0.90+0.20*cloud(vec3<f32>(in.uv*30.,4.));
        high=0.00030*weave*k;
        rough=0.92;
        sheen=0.7;
    }
    let wet=weather.x*smoothstep(-0.4,0.6,n0.y);
    if kind<4.5 && kind>=0. && (kind<2.5||kind>3.5) || kind>6.5 {
        color*=1.-0.38*wet;
        rough=mix(rough,0.24,0.7*wet);
    }
    pbr.N=bump(n0,in.world_position.xyz,high);
    pbr.material.base_color=vec4<f32>(color,1.);
    pbr.material.perceptual_roughness=clamp(rough,0.045,1.);
    pbr.material.metallic=metal;
    pbr.material.reflectance=vec3<f32>(select(select(0.42,0.20,kind>3.5&&kind<4.5),0.30,kind<1.5));
    if coated>0. {pbr.material.reflectance=vec3<f32>(0.62);}
    let shut=mix(0.18,1.,open);
    pbr.diffuse_occlusion=vec3<f32>(shut);
    pbr.specular_occlusion=shut*shut;
    var lit=apply_pbr_lighting(pbr);
    if lights.n_directional_lights>0u {
        let key=lights.directional_lights[0];
        let sun=key.direction_to_light.xyz;
        // Hair catches the light at a slant, on the lit side most.
        let edge=pow(1.-nv,3.2)*(0.30+0.70*clamp(dot(pbr.N,sun)*0.7+0.3,0.,1.));
        let soft=color*0.60+vec3<f32>(0.011,0.010,0.009);
        lit=vec4<f32>(lit.rgb+soft*edge*sheen*shut*key.color.rgb*view.exposure*0.30,lit.a);
        let ground=0.5-0.5*pbr.N.y;
        lit=vec4<f32>(lit.rgb+color*vec3<f32>(0.052,0.055,0.040)*ground*shut*key.color.rgb*view.exposure,lit.a);
    }
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(pbr,vec4<f32>(lit.rgb,1.));
    return out;
}
