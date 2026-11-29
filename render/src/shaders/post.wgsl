// What is drawn from the finished picture of the bricks (see `post.rs`):
// the halo round glowing bricks, and the picture with its halo put back
// over the view.
//
// The halo is the light of glowing faces spread over the pixels round
// them, as a camera's lens and a game engine's bloom spread a bright
// light. The lit pass leaves each pixel's share of halo in the picture's
// alpha, as one less the share (so the alpha of every other pixel is 1,
// as a picture's must be). Here the glowing pixels are gathered into a
// picture a quarter the size each way, blurred across and then down,
// and added over the view.
//
// This file is made into a shader on its own, without `common.wgsl`: it
// uses none of the scene's globals.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var blend: sampler;
// The blurred halo, which the picture is put back with.
@group(0) @binding(2) var halo: texture_2d<f32>;

// How strongly the halo is added over the view.
const HALO = 1.6;

@vertex
fn post_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the screen: corners at (-1, -1), (3, -1)
    // and (-1, 3).
    let corner = vec2<f32>(f32(vertex & 1u), f32(vertex >> 1u)) * 4.0 - 1.0;
    return vec4<f32>(corner, 0.0, 1.0);
}

// The glowing light of the 4 by 4 pixels of the picture under one pixel
// of the halo. Four filtered reads, each between four pixels, average all
// sixteen.
@fragment
fn gather_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(source));
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < 4u; i++) {
        let off = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        let read = textureSampleLevel(source, blend, (pixel.xy * 4.0 + off) / size, 0.0);
        sum += read.rgb * (1.0 - read.a);
    }
    return vec4<f32>(sum / 4.0, 1.0);
}

// A Gaussian blur along one axis, 17 pixels wide, in five filtered reads:
// each read between two pixels takes both with their weights.
// https://www.rastergrid.com/blog/2010/09/efficient-gaussian-blur-with-linear-sampling/
const OFFSETS = array<f32, 3>(1.411764705882353, 3.2941176470588234, 5.176470588235294);
const WEIGHTS = array<f32, 3>(0.2969069646728344, 0.09447039785044732, 0.010381362401148057);
const MIDDLE = 0.1964825501511404;

// The axis the blur runs along, set when its pipeline is made: (1, 0)
// across, (0, 1) down.
override across: f32;

@fragment
fn blur_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(source));
    let step = vec2<f32>(across, 1.0 - across) / size;
    let at = pixel.xy / size;
    var sum = textureSampleLevel(source, blend, at, 0.0).rgb * MIDDLE;
    for (var i = 0u; i < 3u; i++) {
        let off = step * OFFSETS[i];
        sum += textureSampleLevel(source, blend, at + off, 0.0).rgb * WEIGHTS[i];
        sum += textureSampleLevel(source, blend, at - off, 0.0).rgb * WEIGHTS[i];
    }
    return vec4<f32>(sum, 1.0);
}

// The picture as it was drawn, pixel for pixel, where no halo is drawn:
// for a frame whose passes after the picture are only reflections, and on
// the software renderer, where the filtered read of the halo below cost
// as much as the rest of the frame.
@fragment
fn copy_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureLoad(source, vec2<u32>(pixel.xy), 0).rgb, 1.0);
}

// The picture as it was drawn, pixel for pixel, with the halo over it.
// Its alpha is 1: the picture is opaque wherever anything is drawn.
// The halo is laid round a glowing face and not over it: over the face it
// washed a bright colour out towards white, where the face is to keep its
// own colour. A glowing face leaves at most 0.9 in the alpha (glow 1 and
// up; at 0 it has no halo to lay), so the halo fades out from 1 to there,
// which also blends it at a face's smoothed edge.
@fragment
fn finish_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let picture = textureLoad(source, vec2<u32>(pixel.xy), 0);
    let at = pixel.xy / vec2<f32>(textureDimensions(source));
    let glow = textureSampleLevel(halo, blend, at, 0.0).rgb;
    let round = smoothstep(0.9, 1.0, picture.a);
    return vec4<f32>(picture.rgb + glow * HALO * round, 1.0);
}
