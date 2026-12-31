// Shadow and velocity passes use exactly the same wind, UVs, mip level and
// alpha test as the forward pass. The single-channel mask needs no RGB fetch.
#import bevy_pbr::{prepass_io, mesh_view_bindings::view}
#ifdef MOTION_VECTOR_PREPASS
#import bevy_pbr::pbr_prepass_functions::calculate_motion_vector
#endif

@group(2) @binding(104) var mask: texture_2d<f32>;
@group(2) @binding(105) var mask_sampler: sampler;

@fragment
fn fragment(in: prepass_io::VertexOutput)
#ifdef PREPASS_FRAGMENT
    -> prepass_io::FragmentOutput
#endif
{
    let alpha=textureSampleBias(mask,mask_sampler,in.uv,view.mip_bias).r;
    if alpha < LEAF_MASK_THRESHOLD { discard; }
#ifdef PREPASS_FRAGMENT
    var out: prepass_io::FragmentOutput;
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth=in.unclipped_depth;
#endif
#ifdef MOTION_VECTOR_PREPASS
    out.motion_vector=calculate_motion_vector(in.world_position,in.previous_world_position);
#endif
    return out;
#endif
}
