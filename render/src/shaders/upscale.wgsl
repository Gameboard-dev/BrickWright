// Stretches the scene, drawn smaller than the picture, over the whole
// picture. Only a renderer that draws on the processor does this (see
// `renderer.rs`): each pixel costs it time, so it draws the scene `shrink`
// times smaller each way, and each pixel of the scene fills a square of the
// picture's pixels here.
//
// Each picture pixel reads its scene pixel as it is, with no filtering:
// the scene is a whole number of times smaller, so nothing is blurred,
// and a filtered read cost Windows' software renderer about 120 ms a
// frame at 1600 by 900, where this costs under 2.
//
// This file is made into a shader on its own, without `common.wgsl`: it
// uses none of the scene's globals, and its own binding is group 0's.

// How many pixels of the picture one pixel of the scene covers each way,
// set by `renderer.rs` when the pipeline is made.
override shrink: u32;

@group(0) @binding(0) var scene: texture_2d<f32>;

@vertex
fn upscale_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the screen: corners at (-1, -1), (3, -1)
    // and (-1, 3).
    let corner = vec2<f32>(f32(vertex & 1u), f32(vertex >> 1u)) * 4.0 - 1.0;
    return vec4<f32>(corner, 0.0, 1.0);
}

@fragment
fn upscale_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let at = min(vec2<u32>(pixel.xy) / shrink, textureDimensions(scene) - 1u);
    return textureLoad(scene, at, 0);
}
