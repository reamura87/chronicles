#import bevy_pbr::{forward_io::VertexOutput,mesh_view_bindings::{view,fog,lights,globals}}
@group(2) @binding(0) var<uniform> sun:vec4<f32>;
@group(2) @binding(1) var<uniform> zenith:vec4<f32>;
@group(2) @binding(2) var<uniform> horizon:vec4<f32>;
@group(2) @binding(3) var<uniform> clouds:vec4<f32>;
fn hash(p:vec3<f32>)->f32 {
    let v=fract(p*vec3<f32>(0.1031,0.1030,0.0973));
    let h=v+dot(v,v.yxz+33.33);
    return fract((h.x+h.y)*h.z);
}
fn noise(q:vec2<f32>)->f32 {
    let p=vec3<f32>(floor(q),8.);
    let f=smoothstep(vec2<f32>(0.),vec2<f32>(1.),fract(q));
    return mix(mix(hash(p),hash(p+vec3<f32>(1.,0.,0.)),f.x),
        mix(hash(p+vec3<f32>(0.,1.,0.)),hash(p+vec3<f32>(1.,1.,0.)),f.x),f.y);
}
// Humidity, thermal lift, rain deck and deep convection.
@group(2) @binding(4) var<uniform> strata:vec4<f32>;
@group(2) @binding(5) var<uniform> observer:vec4<f32>;
@group(2) @binding(6) var<uniform> air:vec4<f32>;

@group(2) @binding(7) var relief:texture_2d<f32>;
@group(2) @binding(8) var terrainSampler:sampler;
@group(2) @binding(9) var vapor:texture_3d<f32>;
@group(2) @binding(10) var skySampler:sampler;
@group(2) @binding(11) var<uniform> groundFog:vec4<f32>;
@group(2) @binding(16) var<uniform> shelfOrigin:vec4<f32>;

struct CelestialUniform {
    eq_x: vec4<f32>,
    eq_y: vec4<f32>,
    eq_z: vec4<f32>,
    moon: vec4<f32>,
};
struct StarCatalog {
    pos_mag: array<vec4<f32>, 64>,
    col_seed: array<vec4<f32>, 64>,
};
@group(2) @binding(12) var<uniform> celestial: CelestialUniform;
@group(2) @binding(13) var<uniform> starCatalog: StarCatalog;
@group(2) @binding(14) var milkyWay: texture_2d<f32>;
@group(2) @binding(15) var milkySampler: sampler;

// Project equatorial direction onto its dominant cube face with equal-angle `atan`
// mapping so background stars never pinch at the celestial poles.
fn cubeFaceStarLayer(
    eq: vec3<f32>,
    scale: f32,
    layerSeed: f32,
    mwBoost: f32,
    t: f32,
    scintAmp: f32,
) -> vec3<f32> {
    let a = abs(eq);
    var face: f32 = 0.;
    var uv = vec2<f32>(0.);
    if a.x >= a.y && a.x >= a.z {
        face = select(1., 0., eq.x >= 0.);
        uv = vec2<f32>(eq.y, eq.z) / a.x;
    } else if a.y >= a.x && a.y >= a.z {
        face = select(3., 2., eq.y >= 0.);
        uv = vec2<f32>(eq.x, eq.z) / a.y;
    } else {
        face = select(5., 4., eq.z >= 0.);
        uv = vec2<f32>(eq.x, eq.y) / a.z;
    }
    let ang = atan(uv) / 0.78539816;
    let p = (ang * 0.5 + 0.5) * scale;
    let cell = floor(p);
    let key = vec3<f32>(cell, face * 19. + layerSeed);
    let h1 = hash(key);
    let threshold = mix(0.76, 0.42, mwBoost);
    if h1 < threshold {
        return vec3<f32>(0.);
    }
    let h2 = hash(key + vec3<f32>(17.3, 41.7, 5.1));
    let h3 = hash(key + vec3<f32>(3.7, 23.9, 13.3));
    let jitter = vec2<f32>(h2, h3) * 0.64 + 0.18;
    let d = length(fract(p) - jitter);
    let magNorm = (h1 - threshold) / (1.0 - threshold);
    let core = exp(-d * d * 95.0);
    let halo = exp(-d * 18.0) * 0.12;
    let twinkle = 1.0 + scintAmp * (0.6 * sin(t * (2.1 + 3.4 * h2) + h3 * 25.1) + 0.4 * sin(t * (4.7 + 2.3 * h3) + h1 * 37.7));
    let tint = mix(vec3<f32>(0.72, 0.84, 1.0), vec3<f32>(1.0, 0.86, 0.68), h2 * h2);
    return tint * (core + halo) * (0.28 + 1.35 * magNorm * magNorm) * (1.0 + 0.55 * mwBoost) * max(twinkle, 0.35);
}

fn celestialSky(ray: vec3<f32>, sunDot: f32) -> vec3<f32> {
    let vis = celestial.eq_y.w;
    if vis <= 0.002 || ray.y <= 0.005 {
        return vec3<f32>(0.);
    }
    let airmass = smoothstep(0.012, 0.24, ray.y);
    let eq = normalize(vec3<f32>(
        dot(ray, celestial.eq_x.xyz),
        dot(ray, celestial.eq_y.xyz),
        dot(ray, celestial.eq_z.xyz),
    ));
    let ra = atan2(eq.y, eq.x);
    let mw_uv = vec2<f32>(
        fract(ra / 6.28318530718),
        clamp(0.5 - asin(clamp(eq.z, -1., 1.)) / 3.14159265359, 0., 1.),
    );
    // Explicit LOD 0 avoids wrap-seam mip derivatives across atan2(+pi/-pi).
    let mw = textureSampleLevel(milkyWay, milkySampler, mw_uv, 0.);
    let moonWash = 1.0 - 0.38 * celestial.moon.w * max(celestial.moon.y, 0.) * (1. - 0.5 * clouds.x);
    let t = celestial.eq_x.w;
    let scintAmp = mix(0.28, 0.08, smoothstep(0.04, 0.65, ray.y));

    var out = mw.rgb * (0.95 * vis * airmass * moonWash * (1. - 0.6 * clouds.x));
    out += cubeFaceStarLayer(eq, 92., 7., mw.a, t, scintAmp) * (0.58 * vis * airmass * moonWash);
    out += cubeFaceStarLayer(eq, 196., 31., mw.a, t, scintAmp * 0.65) * (0.36 * vis * airmass * moonWash);

    // 64 real J2000 catalog stars forming recognizable constellations.
    for (var i = 0u; i < 64u; i += 1u) {
        let pm = starCatalog.pos_mag[i];
        let d = dot(eq, pm.xyz);
        if d <= 0.9990 {
            continue;
        }
        let cs = starCatalog.col_seed[i];
        let ang2 = max(0., 2. * (1. - d));
        let core = exp(-ang2 * 1.45e6);
        let halo = exp(-ang2 * 1.35e5) * 0.24;
        let glint = select(0., exp(-ang2 * 2.4e4) * 0.075, pm.w > 1.25);
        let twinkle = 1.0 + scintAmp * (0.65 * sin(t * (2.6 + 0.07 * f32(i)) + cs.w)
            + 0.35 * sin(t * (5.3 + 0.11 * f32(i)) + cs.w * 1.9));
        // Suppress bright stars only very close to the solar disc.
        let sunClear = 1. - smoothstep(0.985, 0.998, sunDot);
        out += cs.rgb * pm.w * (core * 1.45 + halo + glint) * vis * airmass * sunClear * max(twinkle, 0.45);
    }
    return out;
}

fn shadedMoon(ray: vec3<f32>, sunDir: vec3<f32>) -> vec3<f32> {
    let moonDir = celestial.moon.xyz;
    let d = dot(ray, moonDir);
    if d < 0.96 || ray.y <= -0.04 {
        return vec3<f32>(0.);
    }
    let skyFade = smoothstep(-0.024, 0.035, ray.y) * (1. - smoothstep(0.35, 0.85, strata.z));
    let halo = vec3<f32>(0.55, 0.72, 0.96) * (0.11 * pow(max(d, 0.), 90.) * (0.25 + 0.75 * celestial.moon.w));
    let cosR = 0.99945;
    if d <= cosR - 0.00018 {
        return halo * skyFade;
    }
    let edge = smoothstep(cosR - 0.00018, cosR + 0.00004, d);
    let refUp = select(vec3<f32>(0., 1., 0.), vec3<f32>(1., 0., 0.), abs(moonDir.y) > 0.92);
    let right = normalize(cross(refUp, moonDir));
    let up = cross(moonDir, right);
    let rSin = sqrt(max(0., 1. - cosR * cosR));
    let dx = dot(ray, right) / rSin;
    let dy = dot(ray, up) / rSin;
    let rr = dx * dx + dy * dy;
    let dz = sqrt(max(0., 1. - rr));
    let sphereN = normalize(right * dx + up * dy - moonDir * dz);
    let lit = smoothstep(-0.06, 0.14, dot(sphereN, sunDir));
    let maria = 0.76 + 0.24 * noise(vec2<f32>(dx * 3.8 + 1.2, dy * 3.8 - 0.7));
    let earthshine = vec3<f32>(0.055, 0.085, 0.135) * (1. - lit) * (1. - smoothstep(0., 0.5, sun.w));
    let moonTint = vec3<f32>(0.92, 0.94, 0.98) * (1.35 * lit * maria) + earthshine;
    return (halo + moonTint * edge) * skyFade;
}



fn vaporField(p:vec3<f32>)->vec2<f32>{
    return textureSampleLevel(vapor,skySampler,p,0.).rg;
}

fn span(x:f32,a:f32,b:f32)->f32 {return clamp((x-a)/(b-a),0.,1.);}

// How much cloud a place carries, seen from above. Every cloud is thickest
// in its middle, which is what gives it a flat foot and a domed head.
fn cover(p:vec2<f32>)->f32 {
    let amount=mix(clamp(0.10+0.72*clouds.x+0.12*strata.x+0.3*strata.z,0.,1.1),0.27,strata.w);
    let broad=vaporField(vec3<f32>(p.x,1310.,p.y)*0.00021).r;
    let group=vaporField(vec3<f32>(p.x+700.,290.,p.y)*0.00062).r;
    return span(0.52*broad+0.48*group,0.70-0.25*amount,0.86-0.25*amount);
}

// Heaped clouds, a rain deck and thunderheads share one field of billows.
// `detail` is left out where only the mass of the cloud matters.
fn density(p:vec3<f32>,detail:bool)->f32 {
    let h=p.y;
    let storm=strata.w;
    let rain=strata.z*(1.-storm);
    let drift=vec3<f32>(0.,-clouds.y*0.9,0.);
    let puff=vaporField((p+drift)*vec3<f32>(0.00172,0.0021,0.00172));
    let lift=clamp(strata.y+0.25-0.42*air.z,0.,1.);
    let mass=cover(p.xz);
    let foot=128.+14.*puff.r;
    let deep=mix(mix(46.,92.+205.*lift,mass),190.,rain);
    let y=(h-foot)/deep;
    var body=0.;
    if y>0. && y<1.25 && mass>0. {
        let dome=smoothstep(0.,0.09,y)*(1.-smoothstep(0.30,1.18,y));
        let full=mix(mass,max(mass,0.86),rain);
        body=span(0.95*(puff.r-0.57)+0.95*full*dome,0.27,0.60);
    }
    if storm>0.001 {
        // One thunderhead to a cell: a dark wide foot, a tower of stacked
        // billows and, where the air stops rising, an anvil blown downwind.
        let wind=vec2<f32>(0.87,0.49);
        let grid=p.xz/2900.+0.5;
        let cell=floor(grid);
        let jitter=vec2<f32>(hash(vec3<f32>(cell,3.)),hash(vec3<f32>(cell,7.)))-0.5;
        let top=690.+150.*hash(vec3<f32>(cell,17.));
        let t=(h-122.)/(top-122.);
        if t>0. && t<1.1 {
            var at=(fract(grid)-0.5)*2900.-jitter*620.;
            at-=wind*170.*t*t;
            let turret=vaporField(p*0.00074+vec3<f32>(0.,-clouds.y*0.0006,0.));
            let shelf=smoothstep(0.70,0.90,t);
            let along=dot(at,wind)-shelf*330.;
            let across=dot(at,vec2<f32>(-wind.y,wind.x));
            let r=length(vec2<f32>(along/(1.+0.75*shelf),across));
            let waist=350.-130.*smoothstep(0.,0.34,t)+70.*sin(t*9.+7.*jitter.x)*(1.-shelf);
            let reach=mix(waist,590.,shelf);
            let heap=(turret.r-0.55)*mix(720.,980.,shelf)+(puff.r-0.55)*mix(420.,330.,shelf);
            let lid=1.-smoothstep(0.90,1.04,t+0.24*(turret.r-0.5)+0.16*(puff.r-0.5)+0.00009*r);
            let under=smoothstep(0.,0.035,t);
            let ice=mix(1.,0.55*smoothstep(0.78,0.88,t+0.12*(puff.r-0.5)),step(waist+110.,r)*step(0.6,t));
            let tower=smoothstep(-10.,120.,reach+heap-r)*lid*under*ice;
            body=mix(body,max(tower,body),smoothstep(0.,0.75,storm));
        }
    }
    if !detail || body<=0. {return body;}
    // Worn away from outside in, so that the heart stays whole.
    let worn=0.64*vaporField((p+drift*1.7)*0.0031).g+0.36*vaporField(p*0.0094).g;
    return clamp((body-span(worn,0.30,0.80)*0.56*(1.-0.66*body))*2.1,0.,1.);
}

fn henyey(c:f32,g:f32)->f32 {
    let k=1.+g*g-2.*g*c;
    return (1.-g*g)/(k*sqrt(k));
}

// The same solar spectrum lights the cloud edges, ridges and sea.
// horizon.a is the twilight weight supplied by the daylight controller.
fn solarColor()->vec3<f32> {
    let amber=mix(vec3<f32>(1.,0.44,0.135),vec3<f32>(1.,0.285,0.065),smoothstep(-0.5,0.5,-sun.x));
    return mix(vec3<f32>(1.,0.955,0.88),amber,horizon.a);
}

fn cloudsAlong(ray:vec3<f32>,sky:vec3<f32>,facing:f32,limit:f32,jitter:f32)->vec3<f32> {
    if ray.y<=0.018 {return sky;}
    let origin=vec3<f32>(observer.x-air.x,observer.z,observer.y-air.y);
    let begin=max(0.,(118.-observer.z)/ray.y);
    let end=min(limit,min(3300.+1000.*strata.w,(500.+390.*strata.w-observer.z)/ray.y));
    if end<=begin {return sky;}
    let rain=strata.z*(1.-0.8*strata.w);
    let dim=1.-0.60*rain;
    let lightDir=normalize(vec3<f32>(sun.x,max(sun.y,0.19),sun.z));
    // Bright rims towards the sun, a soft body everywhere else.
    let phase=0.62*henyey(facing,0.62)+0.55*henyey(facing,-0.18);
    let direct=solarColor()*(1.33*sun.w+0.27*horizon.a)*min(phase,3.4)*(1.-0.66*rain);
    let top=zenith.rgb*0.60+horizon.rgb*0.45+solarColor()*(0.31*sun.w+0.17*horizon.a);
    let below=mix(zenith.rgb,horizon.rgb,0.42)*vec3<f32>(0.40,0.45,0.54)*(1.-0.66*strata.w);
    // Long strides through clear air, short ones inside a cloud.
    let most=i32(44.+air.w*30.+strata.w*14.);
    var stride=clamp((end-begin)/22.,20.,112.);
    let fine=stride*0.22;
    var dist=begin+stride*jitter;
    var trans=1.;
    var radiance=vec3<f32>(0.);
    var inside=0;
    // Never look again at what has been walked through.
    var walked=begin;
    for(var i=0;i<most;i+=1) {
        if dist>=end || trans<0.02 {break;}
        let p=origin+ray*dist;
        if inside==0 {
            if density(p,false)<=0.01 {dist+=stride;continue;}
            // Step back to the edge that was jumped over.
            inside=4;
            // The edge lies in this stride; halve it until it is found.
            var back=stride*0.5;
            dist-=back;
            for(var k=0;k<5;k+=1) {
                back*=0.5;
                dist+=select(back,-back,density(origin+ray*dist,false)>0.01);
            }
            dist=max(walked,dist+fine*(jitter-0.5)*0.5);
            continue;
        }
        let rho=density(p,true);
        if rho<=0.008 {inside-=1;dist+=fine;walked=dist;continue;}
        inside=4;
        let depth=26.*density(p+lightDir*24.,true)+58.*density(p+lightDir*76.,false)+120.*density(p+lightDir*178.,false);
        // Light that is scattered many times goes deeper than straight light.
        let lit=0.84*exp(-depth*0.040)+0.16*exp(-depth*0.010);
        let powder=1.-0.55*exp(-rho*5.)*(1.-max(facing,0.));
        let height=span(p.y,125.,330.+390.*strata.w);
        // Little sky reaches the middle of a deep cloud.
        let fill=mix(below,top,height)*(0.42+0.58*exp(-depth*0.012));
        let glow=vec3<f32>(0.57,0.71,1.)*clouds.z*(1.-0.6*height);
        let seen=(fill*dim+direct*lit*powder+glow);
        let alpha=1.-exp(-rho*fine*0.027);
        let far=1.-exp(-max(dist-900.,0.)*0.00019);
        radiance+=trans*alpha*mix(seen,sky,far*0.82);
        trans*=1.-alpha;
        dist+=fine;
    }
    let lowMist=smoothstep(0.018,0.09,ray.y);
    return mix(sky,radiance+sky*trans,lowMist);
}
// Actual world-space mountain vertices carry their biome pigment. Texture
// noise provides stone detail only. Elevation and silhouettes come from the mesh.
#ifdef VERTEX_COLORS
fn slopes(p:vec3<f32>,normal:vec3<f32>,pigment:vec4<f32>,ray:vec3<f32>,d:f32)->vec3<f32> {
    let warp=textureSampleLevel(relief,terrainSampler,p.xz/2973.+p.y*vec2<f32>(0.0003,-0.0004),0.).rg;
    // Project onto two oblique axes and bend them with the large folds.
    // This breaks the regular repetition over flat, distant forest floors.
    let across=vec2<f32>(p.x*0.92+p.z*0.39,p.z*0.92-p.x*0.39);
    let folded=textureSampleLevel(relief,terrainSampler,across/283.+warp*0.79+p.y*vec2<f32>(0.0022,-0.0017),0.).rg;
    let facets=(folded-vec2<f32>(0.5))*0.65;
    let n=normalize(normal+vec3<f32>(facets.x,0.,facets.y));
    let uv=p.xz+vec2<f32>(p.y*0.52,-p.y*0.85)+warp*173.+folded*8.;
    let grit=textureSampleLevel(relief,terrainSampler,uv/1400.,0.).g;
    let striation=textureSampleLevel(relief,terrainSampler,uv/358.,0.).g;
    let rock=smoothstep(0.21,0.69,1.-n.y+grit*0.19+p.y*0.000035);
    let forest=textureSampleLevel(relief,terrainSampler,(across+warp*256.)/967.,0.).r;
    // Fractures follow the steepest gullies. Pale fans collect below them.
    // Reuse the folded fields so distant hills need no extra texture samples.
    let cover=smoothstep(0.007,0.085,pigment.g-max(pigment.r,pigment.b));
    let groves=smoothstep(0.35,0.69,forest*0.52+warp.g*0.32+folded.x*0.16);
    let woodland=mix(vec3<f32>(0.205,0.265,0.085),vec3<f32>(0.026,0.082,0.039),groves);
    let plants=mix(pigment.rgb,woodland,cover*(0.48+0.35*groves));
    let chips=smoothstep(0.45,0.77,folded.g*0.65+grit*0.35);
    let cleavage=smoothstep(0.55,0.81,striation*0.68+grit*0.32);
    let ledge=mix(vec3<f32>(0.135,0.15,0.176),vec3<f32>(0.34,0.284,0.226),warp.x);
    let exposure=rock*(0.68+0.32*chips);
    let fan=smoothstep(0.085,0.2,pigment.r-pigment.b)*smoothstep(0.53,0.89,n.y)*(1.-cover);
    let sand=plants*mix(vec3<f32>(0.94,0.97,1.),vec3<f32>(1.3,1.19,1.05),fan);
    let bare=mix(sand*(0.45+0.57*forest),ledge,exposure)*(1.-0.47*cleavage*rock);
    // Snow retention varies with the local climate and angle of repose.
    let white=smoothstep(0.40,0.74,pigment.r+0.30*(grit-0.5)+0.22*(striation-0.5))
        *smoothstep(-0.055,0.032,pigment.b-pigment.r);
    let snow=white*smoothstep(0.28,0.72,n.y+0.24*(grit-striation));
    let ice=smoothstep(0.18,0.41,pigment.b-pigment.r)*smoothstep(0.21,0.61,pigment.g);
    let drift=mix(vec3<f32>(0.61,0.72,0.84),vec3<f32>(0.92,0.94,0.97),grit);
    let albedo=mix(mix(bare,drift,snow),pigment.rgb*(0.82+0.25*striation),ice);
    let direct=max(dot(n,sun.xyz),0.)*sun.w*(1.-clouds.x);
    let bounced=mix(zenith.rgb,horizon.rgb,0.35)*(0.28+0.4*n.y);
    let rockShade=clamp(0.81+dot(n,vec3<f32>(0.35,0.31,-0.39))+0.81*(folded.x-0.5),0.4,1.32);
    let lit=albedo*(bounced+direct*solarColor()*1.38)*(0.42+grit*0.6+striation*0.5)*rockShade;
    let glow=pow(max(dot(ray,sun.xyz),0.),8.)*sun.w*(1.-clouds.x);
    let airlight=mix(horizon.rgb,zenith.rgb*vec3<f32>(0.57,0.79,1.06),0.52*smoothstep(0.,1800.,d));
    let tint=airlight+solarColor()*0.21*glow;
    let above=smoothstep(115.,1300.,view.world_position.y)*(1.-clouds.x);
    let haze=1.-exp(-d*(mix(0.00025,0.000064,above)+air.z*0.0021+strata.z*0.00032));
    // A low inversion layer gathers along sheltered valleys. Its upper
    // boundary follows the cloud deck, leaving high, sunlit ridges clear.
    let inversion=1.-smoothstep(200.,1150.+clouds.x*490.,p.y+230.*(warp.x-0.5));
    let basin=inversion*smoothstep(430.,2300.,d)*(0.12+0.28*air.z+0.11*clouds.x);
    let low=(1.-smoothstep(0.,510.,p.y-view.world_position.y))*mix(0.25,0.045,above)+basin;
    let distant=mix(lit,tint,clamp(haze+low*(1.-haze),0.,1.));
    let extinction=groundFog.w*d;
    let near=mix(lit,groundFog.rgb,1.-exp(-extinction*extinction));
    let shaded=mix(near,distant,smoothstep(0.,0.45,pigment.a));
    return shaded;
}
// The ocean uses the same repeatable turbulence field for wind streaks.
fn offshore(p:vec2<f32>,ray:vec3<f32>,d:f32)->vec3<f32> {
    let wind=normalize(air.xy+vec2<f32>(0.029,0.012));
    let q=vec2<f32>(dot(p,wind),dot(p,vec2<f32>(-wind.y,wind.x)));
    let t=clouds.y;
    let swell=textureSampleLevel(relief,terrainSampler,q*vec2<f32>(0.004,0.0018)-vec2<f32>(t*0.004,0.),0.).rg;
    let ripples=textureSampleLevel(relief,terrainSampler,q*vec2<f32>(0.022,0.0043)+vec2<f32>(-t*0.006,t*0.001),0.).g;
    let fine=(ripples-0.50)*(1.-smoothstep(120.,430.,d));
    let slope=(swell.y-0.5)*0.15+fine*0.13;
    let n=normalize(vec3<f32>(wind.x*slope,1.,wind.y*slope+(swell.x-0.44)*0.084));
    let reflected=reflect(ray,n);
    let grazing=pow(1.-clamp(dot(n,-ray),0.,1.),4.);
    let sky=mix(horizon.rgb,zenith.rgb,smoothstep(0.,0.8,reflected.y));
    let deep=vec3<f32>(0.027,0.165,0.171)*(0.15+sun.w*0.85)*(1.-0.53*clouds.x);
    let streak=0.78+0.37*swell.x+0.26*fine;
    let glint=pow(max(0.,dot(reflected,sun.xyz)),145.)*sun.w*(1.-clouds.x);
    let lit=mix(deep*streak,sky,0.13+grazing*0.52)+solarColor()*glint*(0.63+2.4*swell.y);
    let haze=1.-exp(-d*(0.00063+0.003*air.z+0.001*strata.z));
    // Match the foreground air column over the shelf. Fade into the
    // marine horizon only after the near banks have vanished in the haze.
    let optical=groundFog.w*d;
    let shelf=mix(lit,groundFog.rgb,1.-exp(-0.69*optical*optical));
    return mix(shelf,mix(lit,horizon.rgb,haze),smoothstep(1.3,4.2,optical));
}
#endif

// Keep distant mountain rings and offshore water behind the same ash veil
// as the walking mesh, even where the normal valley haze has faded.
fn ashVeil(color:vec3<f32>,distance_to_eye:f32)->vec3<f32> {
    let ash=shelfOrigin.z;
    if ash<=0. {return color;}
    let depth=0.079*ash*ash*distance_to_eye;
    return mix(color,groundFog.rgb,1.-exp(-depth*depth));
}
@fragment
fn fragment(in:VertexOutput)->@location(0) vec4<f32> {
    let ray=normalize(in.world_position.xyz-view.world_position);
    let a=dot(ray,sun.xyz);
    // Looking away from a low sun, the band above the horizon stays cool.
    let opposite=1.-smoothstep(-0.95,0.36,a);
    let low=mix(horizon.rgb,vec3<f32>(0.34,0.187,0.31),0.72*horizon.a*opposite);
    let height=sqrt(clamp(ray.y*1.36,0.,1.));
    var sky=mix(low,zenith.rgb,height);
    let glow=max(a,0.);
    let fair=(sun.w+0.42*horizon.a)*(1.-clouds.x);
    let veil=1.-smoothstep(0.,0.47,abs(ray.y));
    sky+=fair*(low*0.24*veil+solarColor()*pow(glow,6.)*(0.245+0.49*horizon.a));
#ifdef VERTEX_COLORS
    let distance_to_eye=distance(in.world_position.xyz,view.world_position);
    if in.color.a<0.5 {
        let ground=slopes(in.world_position.xyz,in.world_normal,in.color,ray,distance_to_eye);
        // Match the sky's directional scattering as the last ring fades.
        // A constant horizon colour leaves its square outer rim visible.
        let ridges=mix(ground,sky,smoothstep(8200.,13400.,distance_to_eye));
        let seen=cloudsAlong(ray,ridges,a,distance_to_eye,0.5);
        return vec4<f32>(ashVeil(seen,distance_to_eye),1.);
    }
    let point=in.world_position.xz;
    let sea=mix(shelf_light(point),offshore(point,ray,distance_to_eye),
        smoothstep(60.,135.,distance(point,shelfOrigin.xy)));
    if distance_to_eye<2600. {return vec4<f32>(ashVeil(sea,distance_to_eye),1.);}
#else
    if ray.y < -0.30 { return vec4<f32>(sky,1.); }
#endif
    // Scattered daylight still obscures faint stars at the horizon.
    sky += celestialSky(ray, a) * (1. - 0.93 * horizon.a);
    let sunlit = solarColor() * (7.5 * smoothstep(0.99980, 0.99989, a) + 0.75 * pow(max(a, 0.), 98.))
        * smoothstep(-0.024, 0.025, ray.y) * (1. - smoothstep(0.4, 0.83, strata.z));
    sky += sunlit + shadedMoon(ray, sun.xyz);
    // Opaque mountain rings occlude the sky using the main depth buffer.
    // Stable interleaved samples soften slice boundaries without temporal shimmer.
    let grain=fract(52.982*fract(dot(in.position.xy,vec2<f32>(0.06711,0.00584))));
    let cloudy=cloudsAlong(ray,sky,a,4800.,0.42+0.16*grain);
#ifdef VERTEX_COLORS
    return vec4<f32>(ashVeil(mix(sea,cloudy,smoothstep(2600.,15800.,distance_to_eye)),distance_to_eye),1.);
#else
    return vec4<f32>(mix(cloudy,groundFog.rgb,smoothstep(0.,1.,shelfOrigin.z)),1.);
#endif
}
