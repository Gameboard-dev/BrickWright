// The picture of the bricks, drawn into a texture of its own so that the
// passes after it can read it (see `post.rs`), copied into the target.
//
// This file is made into a shader on its own, without `common.wgsl`: it
// uses none of the scene's globals.

@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn post_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the screen: corners at (-1, -1), (3, -1)
    // and (-1, 3).
    let corner = vec2<f32>(f32(vertex & 1u), f32(vertex >> 1u)) * 4.0 - 1.0;
    return vec4<f32>(corner, 0.0, 1.0);
}

// The picture as it was drawn, pixel for pixel, read with no filtering:
// a filtered read cost Windows' software renderer about 120 ms a frame.
// Its alpha is 1: the picture is opaque wherever anything is drawn.
@fragment
fn copy_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureLoad(source, vec2<u32>(pixel.xy), 0).rgb, 1.0);
}
