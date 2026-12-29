#import bevy_pbr::{
    mesh_functions,
    view_transformations::position_world_to_clip,
}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{Vertex,VertexOutput}
#else
#import bevy_pbr::forward_io::{Vertex,VertexOutput}
#endif

// Colour alpha is a local deformation weight, never opacity. The texture
// supplies coverage. A zero tag reproduces the rest mesh exactly.
struct Deformation {
    point: vec3<f32>,
    tilt: f32,
    tint: f32,
}

fn bend(p: vec3<f32>, weight: f32, tag: u32, matrix: mat4x4<f32>, v: Vertex) -> Deformation {
    var d = Deformation(p, 0., 1.);
    let vane = weight >= 5.;
    let code = select(weight, weight - 5., vane);
    if code == 0. || tag == 0u { return d; }
    if code < 0. {
        // The joint guides form a smooth curve down the leg. Upper ends
        // stay in the shoulder/hip. All toes on a planted foot move alike.
        let kind = floor(-0.5 * code);
        let h = -code - 2. * kind;
        let q = clamp(-p.y / h, 0., 1.);
        let foot = unpack2x16snorm(tag);
        let lift = max(0., foot.y);
        let knee = max(0., 1. - abs(q - 0.35) / 0.35);
        let hock = max(0., 1. - abs(q - 0.63) / 0.23);
        let fore = kind < 0.5;
        let bird = kind > 1.5;
        let k = select(0.66, 0.45, fore) * knee - select(0.39, 0.73, fore) * hock;
        let fold = select(k, -0.92 * knee, bird) * lift;
        let t = clamp(q / 0.86, 0., 1.);
        let travel = t * t * (3. - 2. * t);
        let carry = smoothstep(0.14, 0.85, q);
        let roll = lift * clamp(-foot.x * 4., -0.22, 1.);
        let toe = smoothstep(0.78, 0.94, q);
        d.point.z += h * (travel * foot.x + fold);
        d.point.y += h * carry * foot.y - toe * roll * p.z;
        d.tilt = -foot.x * (6. * t * (1. - t)) + toe * roll;
        return d;
    }
    let cue = unpack4x8snorm(tag & 0x00fcfefeu);
    if code >= 4. {
        // A lever in metres from the jaw hinge. Keep the upper bill,
        // nose, eyes and the back of the skull fixed.
        let gape = f32((tag & 1u) | ((tag >> 7u) & 2u) | ((tag >> 14u) & 12u)) / 15.;
        let drop = (code - 4.) * gape;
        d.point.y -= drop;
        d.point.z -= drop * (0.12 + 0.09 * gape);
        d.tilt = 0.16 * gape;
    } else if code > 3. {
        let blink = (f32(((tag >> 24u) & 15u) ^ 3u) - 3.) / 12.;
        d.point.y -= (code - 3.5) * blink;
        d.tint -= 0.93 * max(0.,blink) * blink;
    } else if code >= 2. {
        let tongue = code - 2.;
        d.point.z += tongue * 0.79 * cue.z;
        d.point.y -= tongue * tongue * 3.8 * cue.z;
    } else if code >= 1. {
        // Soft ear cartilage. The tips lag the skull, one ear turns
        // farther toward a sound. Bases are pinned to the skull.
        let lever = code - 1.;
        let ear = f32(bitcast<i32>(tag) >> 28u) / 7.;
        let listen = -ear * select(0.76, 1., p.x > 0.);
        d.point += lever * vec3<f32>(sign(p.x) * (listen * 0.22 - 0.08 * cue.z),
            0.14 * cue.z - 0.13 * listen, -0.43 * listen - 0.12 * cue.z);
    } else {
        // Project world wind into the moving part, without scaling it by
        // the gallery magnification or pinning wind direction to the head.
        let inv_scale = inverseSqrt(dot(matrix[0].xyz, matrix[0].xyz));
        let basis = mat3x3<f32>(matrix[0].xyz, matrix[1].xyz, matrix[2].xyz);
        let air = vec3<f32>(cue.x, 0., cue.y) * basis * inv_scale;
        let flutter = sin(dot(p, vec3<f32>(19.1, 13.8, -15.7)) +
            dot(cue.xyz, vec3<f32>(3.7, 4.9, 1.82)) - code * 3.8);
        let side = vec3<f32>(air.z, 0., -air.x);
        let drift = air * (0.29 + 0.064 * flutter) + side * (0.095 * flutter);
        let spring = vec3<f32>(0.034 * flutter, 0.091, -0.051) * cue.z;
        d.point += (drift + spring) * code;
        d.tilt = (drift.z - spring.y) * min(1., 8. * code);
#ifdef VERTEX_TANGENTS
        if vane {
            // Twist the two vanes around a stiffer shaft. Both sides
            // share positions, since winding also flips tangent.w.
            let side_of_shaft = (v.uv.x * 512. - 220.) / 24.;
            let gust = dot(air, v.tangent.xyz) + 0.45 * cue.z;
            let twist = side_of_shaft * gust * (0.08 + 0.065 * flutter);
            d.point += v.normal * v.tangent.w * (code * twist);
            d.tilt += twist;
        }
#endif
    }
    return d;
}

fn tilt(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = inverseSqrt(1. + a * a);
    return vec3<f32>(v.x, (v.y - a * v.z) * c, (v.z + a * v.y) * c);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let matrix = mesh_functions::get_world_from_local(v.instance_index);
    let d = bend(v.position, v.color.a, mesh_functions::get_tag(v.instance_index), matrix, v);
    let local = vec4<f32>(d.point, 1.);
    out.world_position = mesh_functions::mesh_position_local_to_world(matrix, local);
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.);
#endif
#ifdef PREPASS_PIPELINE
#ifdef MOTION_VECTOR_PREPASS
    let previous = mesh_functions::get_previous_world_from_local(v.instance_index);
    out.previous_world_position = mesh_functions::mesh_position_local_to_world(previous, local);
#endif
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(tilt(v.normal,d.tilt), v.instance_index);
#ifdef VERTEX_TANGENTS
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(matrix, vec4<f32>(tilt(v.tangent.xyz,d.tilt),v.tangent.w), v.instance_index);
#endif
#endif
#else
    out.world_normal = mesh_functions::mesh_normal_local_to_world(tilt(v.normal,d.tilt), v.instance_index);
#ifdef VERTEX_TANGENTS
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(matrix, vec4<f32>(tilt(v.tangent.xyz,d.tilt),v.tangent.w), v.instance_index);
#endif
#endif
    out.uv = v.uv;
    out.color = vec4<f32>(v.color.rgb * d.tint, 1.);
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}
