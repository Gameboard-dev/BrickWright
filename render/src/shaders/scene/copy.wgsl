// One picture copied into another, pixel for pixel (see `copy.rs`): the
// picture of the bricks back into the target after the passes that read
// it, and a scene drawn smaller than the picture stretched over it, as the
// Graphics menu's Render Resolution asks: the scene is drawn at `scale`
// percent of the picture each way, and each pixel of the picture shows the
// pixel of the scene it falls in.
//
// Each pixel reads its pixel of the source as it is, with no filtering: a
// filtered read cost Windows' software renderer about 120 ms a frame at
// 1600 by 900, where this costs under 2. At a scale that divides 100, such
// as 50 or 25 percent, each pixel of the scene fills an equal square of the
// picture; at another, such as 75 percent, some fill one more row or column
// than their neighbours. The alpha is 1: the picture is opaque wherever
// anything is drawn.
//
// The scene is `scale` percent of the picture rounded up (`scaled` in
// `scene/mod.rs`), so `pixel * scale / 100` is always within it; the `min`
// only guards against a picture that changed size this frame.
//
// `screen.wgsl` is put before this file, and not `common.wgsl`: it uses
// none of the scene's globals, and its own binding is group 0's.

// How large the source is against the picture, in percent each way: 100
// for the copy, and for the stretch what `Graphics::scale` says. Set when
// the pipeline is made.
override scale: u32;

@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn copy_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(screen_corner(vertex), 0.0, 1.0);
}

@fragment
fn copy_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let at = min(vec2<u32>(pixel.xy) * scale / 100u, textureDimensions(source) - 1u);
    return vec4<f32>(textureLoad(source, at, 0).rgb, 1.0);
}
