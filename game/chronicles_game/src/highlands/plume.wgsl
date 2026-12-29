#import bevy_pbr::{mesh_functions::get_world_from_local,mesh_view_bindings::view}

@group(2) @binding(0) var<uniform> cycle:vec4<f32>;
@group(2) @binding(1) var<uniform> wind:vec4<f32>;

struct Vertex {
    @builtin(instance_index) instance:u32,
    @location(0) p:vec3<f32>,
    @location(2) uv:vec2<f32>,
    @location(5) own:vec4<f32>,
}
struct Fragment {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
    @location(1) own:vec4<f32>,
    @location(2) age:f32,
    @location(3) local:vec2<f32>,
}
@vertex
fn vertex(v:Vertex)->Fragment {
    var o:Fragment;
    o.uv=v.uv;
    o.own=v.own;
    o.local=v.p.xz;
    let t=cycle.x;
    var p=(get_world_from_local(v.instance)*vec4<f32>(v.p,1.)).xyz;
    var age=0.;
    let r=v.own.yzw;
    let angle=r.y*6.283185;
    let dir=vec3<f32>(cos(angle),0.,sin(angle));
    let drift=vec3<f32>(wind.x,0.,wind.y);
    var width=0.;
    if v.own.x>3.5 {
        // Short flames first, then wind-sheared smoke over the scorched bank.
        let smoke=v.own.x>4.5;
        let passed=cycle.z-r.x;
        let burning=smoothstep(-0.003,0.003,passed)*(1.-smoothstep(0.012,0.09,passed))*cycle.w;
        age=fract(t*select(1.4,0.31,smoke)+r.y*7.6);
        let size=(0.6+1.3*r.z)*burning;
        let height=select(0.28+age,0.8+age*3.2,smoke);
        p+=vec3<f32>(0.,height*size,0.)+drift*size*age*height*0.66;
        width=size*select(0.47,0.38+age*0.73,smoke);
    } else if v.own.x>2.5 {
        // Fine ash falls only around a viewer under the downwind plume.
        let offset=view.world_position-p;
        let axis=drift/max(length(drift),0.001);
        let down=dot(offset,axis);
        let crosswind=abs(offset.x*axis.z-offset.z*axis.x);
        let under=smoothstep(-180.,150.,down)*(1.-smoothstep(1600.,3200.,down))
            *(1.-smoothstep(84.+0.15*down,145.+0.22*down,crosswind));
        let travel=drift*t*1.6-vec3<f32>(0.,t*0.84,0.);
        let local=fract((travel-offset)/14.+r)-0.5;
        p=view.world_position+14.*local;
        width=under*cycle.y*0.024*(1.-smoothstep(0.33,0.5,length(local)));
    } else if v.own.x>1.5 {
        // Ballistic blocks launched at different inclinations and speeds.
        let speed=76.+69.*r.z;
        let life=2.*speed/9.81;
        age=fract(t/life+r.x);
        let dt=age*life;
        p+=dir*dt*(12.+r.x*23.)+vec3<f32>(0.,speed*dt-4.905*dt*dt,0.);
        width=(3.+r.x*9.)*cycle.y*(1.-age);
    } else if v.own.x>0.5 {
        // A buoyant rising column spreads laterally near neutral buoyancy.
        age=fract(r.x+t/(31.+14.*r.z));
        let height=(480.+wind.w*0.72)*cycle.y;
        let cap=smoothstep(0.25,0.93,age);
        p.y+=height*(1.-pow(1.-age,2.1))*(0.86+0.21*r.z);
        p+=drift*(age*age*1750.)+dir*(23.+age*123.+cap*260.)*r.z;
        p+=vec3<f32>(sin(4.*age+angle),0.,cos(8.*age+angle))*age*62.;
        width=(86.+366.*age)*(0.7+0.46*r.z)*cycle.y;
    }
    if v.own.x>0.5 {
        let turn=select(angle+age*1.7,0.,v.own.x>3.5);
        let c=vec2<f32>(v.uv.x*cos(turn)-v.uv.y*sin(turn),v.uv.y*cos(turn)+v.uv.x*sin(turn));
        p+=(view.world_from_view[0].xyz*c.x+view.world_from_view[1].xyz*c.y)*width;
    }
    o.position=view.clip_from_world*vec4<f32>(p,1.);
    o.age=age;
    return o;
}

fn rand(p:vec2<f32>)->f32 {
    var q=fract(p*vec2<f32>(0.1031,0.1030));
    q+=dot(q,q.yx+33.33);
    return fract((q.x+q.y)*q.x);
}
fn noise(p:vec2<f32>)->f32 {
    let i=floor(p);
    let f=fract(p);
    let u=f*f*(3.-2.*f);
    return mix(mix(rand(i),rand(i+vec2<f32>(1.,0.)),u.x),mix(rand(i+vec2<f32>(0.,1.)),rand(i+1.),u.x),u.y);
}
fn fbm(p:vec2<f32>)->f32 {
    return 0.54*noise(p)+0.27*noise(p*2.17+9.3)+0.13*noise(p*4.81+8.7)+0.06*noise(p*9.);
}

@fragment
fn fragment(i:Fragment)->@location(0) vec4<f32>{
    let light=0.15+0.85*wind.z;
    let uv=i.uv;
    if i.own.x<0.5 {
        if i.own.y>cycle.z || i.own.w<=0. {discard;}
        let q=vec2<f32>(uv.x*i.own.z,uv.y-cycle.x*3.2);
        // Rafts of dark clinker drift with the current. The chilled banks
        // remain attached to the terrain as the exposed interior moves on.
        let eddy=noise(i.local*0.72);
        let edge=abs(uv.x)+0.29*(eddy-0.5);
        let core=1.-smoothstep(0.24,0.94,edge);
        let flow=q*vec2<f32>(0.78,0.39)+vec2<f32>(1.8,-2.1)*(eddy-0.5);
        let crust=fbm(flow);
        let grit=noise(flow*13.1);
        let plate=crust+(grit-0.5)*0.084;
        let seam=1.-smoothstep(0.003,0.034,abs(plate-0.49));
        let molten=smoothstep(0.53,0.73,plate+core*0.055);
        let fresh=1.-smoothstep(0.,0.09,cycle.z-i.own.y);
        let hot=max(seam*(0.55+0.45*grit),molten*(0.75+0.21*grit));
        let heat=cycle.w*min(1.,0.037+core*0.075+hot*(0.30+0.70*core)+fresh*0.18);
        let stone=vec3<f32>(0.046,0.039,0.038)*light*(0.22+grit*0.72+crust*0.52);
        let h2=heat*heat;
        let fire=vec3<f32>(3.7*h2,1.05*h2*h2,0.065*h2*h2*h2);
        let a=i.own.w*(1.-smoothstep(0.83,1.02,edge))*smoothstep(0.,0.026,cycle.z-i.own.y);
        return vec4<f32>((stone+fire)*a,a);
    }
    let r=length(uv);
    if r>1. {discard;}
    if i.own.x>3.5 {
        let n=noise(uv*3.1+i.own.z*13.2-vec2<f32>(0.,i.age*4.));
        let opacity=(1.-smoothstep(0.14,1.,r+0.46*(n-0.5)))*smoothstep(0.,0.16,i.age)*(1.-i.age);
        let flame=vec3<f32>(4.3,0.43+1.6*n*(1.-i.age),0.048);
        let smoke=vec3<f32>(0.108,0.092,0.081)*light;
        let a=opacity*select(1.,0.54,i.own.x>4.5);
        return vec4<f32>(select(flame,smoke,i.own.x>4.5)*a,a);
    }
    if i.own.x>2.5 {
        let a=0.74*(1.-smoothstep(0.2,1.,r));
        return vec4<f32>(vec3<f32>(0.22,0.195,0.18)*light*a,a);
    }
    if i.own.x>1.5 {
        let a=(1.-smoothstep(0.2,1.,r))*(1.-i.age);
        return vec4<f32>(vec3<f32>(4.6,0.83,0.07)*a,a);
    }
    let n=fbm(uv*2.4+i.own.y*75.+vec2<f32>(0.,-i.age*4.));
    let billow=r+(0.5-n)*0.73;
    let a=(1.-smoothstep(0.36,0.97,billow))*smoothstep(0.,0.1,i.age)*(1.-smoothstep(0.64,1.,i.age))*0.76;
    let lit=0.26+1.32*n*n+0.23*uv.y;
    let ash=mix(vec3<f32>(0.045,0.034,0.033),vec3<f32>(0.37,0.348,0.33),i.age)*lit*light;
    let glow=vec3<f32>(1.26,0.26,0.03)*pow(1.-i.age,10.)*cycle.y*(1.-n);
    return vec4<f32>((ash+glow)*a,a);
}
