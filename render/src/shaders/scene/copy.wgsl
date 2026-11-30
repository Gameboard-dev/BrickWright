// One picture copied into another, pixel for pixel (see `copy.rs`): the
// picture of the bricks back into the target after the passes that read
// it, and a scene drawn smaller than the picture stretched over it. Only a
// renderer that draws on the processor draws a smaller scene: each pixel
// costs it time, so it draws the scene `shrink` times smaller each way,
// and each pixel of the scene fills a square of the picture's pixels here.
//
// Each pixel reads its pixel of the source as it is, with no filtering:
// the scene is a whole number of times smaller, so nothing is blurred, and
// a filtered read cost Windows' software renderer about 120 ms a frame at
// 1600 by 900, where this costs under 2. The alpha is 1: the picture is
// opaque wherever anything is drawn.
//
// `screen.wgsl` is put before this file, and not `common.wgsl`: it uses
// none of the scene's globals, and its own binding is group 0's.

// How many pixels of the picture one pixel of the source covers each way:
// 1 for the copy, and for the stretch what `Graphics::shrink` says. Set
// when the pipeline is made.
override shrink: u32;

@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn copy_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(screen_corner(vertex), 0.0, 1.0);
}

@fragment
fn copy_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let at = min(vec2<u32>(pixel.xy) / shrink, textureDimensions(source) - 1u);
    return vec4<f32>(textureLoad(source, at, 0).rgb, 1.0);
}
