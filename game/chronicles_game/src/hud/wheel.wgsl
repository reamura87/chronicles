// A ring of slices that light up one after the other, clockwise from the top.
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct Wheel {
    first: vec4<f32>,
    last: vec4<f32>,
    empty: vec4<f32>,
    disc: vec4<f32>,
    ink: vec4<f32>,
    // How full, how many slices, how much it glows, how rough it is drawn.
    state: vec4<f32>,
}
@group(1) @binding(0) var<uniform> w: Wheel;

const TAU: f32 = 6.2831853;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.547);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
        u.y,
    );
}

fn over(top: vec4<f32>, under: vec4<f32>) -> vec4<f32> {
    let a = top.a + under.a * (1.0 - top.a);
    return vec4((top.rgb * top.a + under.rgb * under.a * (1.0 - top.a)) / max(a, 0.0001), a);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * 2.4;
    let px = 2.4 / max(in.size.x, 1.0);
    let rough = w.state.w;
    let r = length(p) + rough * 0.07 * (noise(p * 7.0) - 0.5);
    let turn = fract(atan2(p.x, -p.y) / TAU + 1.0);

    let slices = w.state.y;
    let s = turn * slices;
    let k = floor(s);
    let part = s - k;
    // How far it is to the next cut, along the ring.
    let cut = min(part, 1.0 - part) / slices * TAU * r;
    let slice = smoothstep(0.018, 0.018 + px * 1.5, cut);

    let ring = smoothstep(0.585 - px, 0.585 + px, r) * smoothstep(0.96 + px, 0.96 - px, r);
    let lit = select(0.0, 1.0, part < clamp(w.state.x * slices - k, 0.0, 1.0));
    let full = mix(w.first.rgb, w.last.rgb, (k + 0.5) / slices) * (1.0 + 0.9 * w.state.z);
    // Rounded a little, so that it is a thing and not a chart.
    let round = 1.0 + 0.24 * (1.0 - pow(abs((r - 0.77) / 0.19), 2.0)) - 0.14 * p.y;
    var tone = mix(w.empty, vec4(full * round, 1.0), lit);
    let tooth = mix(1.0, smoothstep(0.16, 0.50, noise(p * 26.0) * 0.65 + noise(p * 9.0) * 0.35), rough);
    tone.a *= ring * slice * mix(1.0, tooth, lit);

    let line = max(
        smoothstep(0.022 + px, 0.022 - px * 0.5, abs(r - 0.575)),
        smoothstep(0.022 + px, 0.022 - px * 0.5, abs(r - 0.972)),
    );
    let disc = vec4(w.disc.rgb, w.disc.a * smoothstep(0.99 + px, 0.99 - px, r));
    // Dark around it, so that it is seen on grass and on snow.
    let dark = vec4(0.0, 0.0, 0.0, 0.42 * smoothstep(1.12, 0.94, r));
    let glow = vec4(w.last.rgb * 1.5, w.state.z * 0.8 * smoothstep(1.2, 0.95, r) * step(0.95, r));

    var c = over(disc, over(glow, dark));
    c = over(tone, c);
    c = over(vec4(w.ink.rgb, w.ink.a * line * mix(1.0, tooth, rough)), c);
    return c;
}
