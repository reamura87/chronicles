// Shared by the simulated coast and the offshore ring. The phase and
// lighting agree over the entire overlap, including the four corners.
// All inputs live in Bevy's existing view bindings.
fn shelf_hash(c:vec2<f32>)->f32 {
    let v=fract(vec3<f32>(c.xyx)*vec3<f32>(0.1031,0.1030,0.0973));
    let h=v+dot(v,v.yzx+33.33);
    return fract((h.x+h.y)*h.z);
}
// The slope of a rough surface. Two sine trains made a lattice of glints.
fn shelf_slope(q:vec2<f32>)->vec2<f32> {
    let c=floor(q);
    let f=fract(q);
    let u=f*f*f*(f*(f*6.-15.)+10.);
    let du=30.*f*f*(f*(f-2.)+1.);
    let a=shelf_hash(c);
    let b=shelf_hash(c+vec2<f32>(1.,0.));
    let d=shelf_hash(c+vec2<f32>(0.,1.));
    let k=a-b-d+shelf_hash(c+vec2<f32>(1.,1.));
    return du*(vec2<f32>(b-a,d-a)+k*u.yx);
}
fn shelf_light(p:vec2<f32>)->vec3<f32> {
    let pos=vec3<f32>(p.x,-0.18,p.y);
    let eye=view.world_position-pos;
    let d=max(length(eye),0.001);
    let v=eye/d;
    let t=globals.time;
    // Crests lie across the wind. Ripples smaller than a pixel widen the
    // path of the sun instead of standing in it one by one.
    let calm=smoothstep(35.,190.,d);
    let q=vec2<f32>(dot(p,vec2<f32>(0.83,0.56)),dot(p,vec2<f32>(-0.56,0.83)));
    let long=shelf_slope(q*vec2<f32>(0.23,0.11)-vec2<f32>(0.21*t,0.));
    let mid=shelf_slope(q.yx*vec2<f32>(0.41,0.72)+17.3-vec2<f32>(0.09*t,0.47*t));
    let fine=shelf_slope(q*vec2<f32>(1.93,1.27)+long-vec2<f32>(0.9*t,0.23*t))*(1.-calm);
    let s=0.036*long+0.034*mid.yx*(1.-0.7*calm)+0.032*fine;
    let n=normalize(vec3<f32>(0.83*s.x-0.56*s.y,1.,0.56*s.x+0.83*s.y));
    let a=long.x;
    let b=mid.y;
    let r=reflect(-v,n);
    let grazing=pow(1.-clamp(dot(n,v),0.,1.),4.);
    let sky=fog.base_color.rgb*vec3<f32>(0.81,0.95,1.);
    var light=vec3<f32>(0.);
    var specular=vec3<f32>(0.);
    for (var i=0u;i<lights.n_directional_lights;i++) {
        let key=lights.directional_lights[i];
        let radiance=key.color.rgb*view.exposure;
        light+=radiance;
        specular+=radiance*pow(max(0.,dot(r,key.direction_to_light)),mix(146.,64.,calm))*mix(1.,0.5,calm);
    }
    let day=clamp(light*0.45,vec3<f32>(0.06),vec3<f32>(1.));
    let sea=vec3<f32>(0.027,0.154,0.169)*day*(0.93+0.04*a+0.03*b);
    let lit=mix(sea,sky,0.12+0.53*grazing)+specular*0.16;
    let optical=d*select(0.0035,fog.be.x,fog.be.x>0. && fog.be.x<0.1);
    let haze=(1.-exp(-0.69*optical*optical))*fog.base_color.a;
    return mix(lit,fog.base_color.rgb,haze);
}
