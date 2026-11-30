// The picture's depth for `reflection.wgsl`, where it is drawn with one sample a
// pixel. `reflection_depth_samples.wgsl` is the same for several: WGSL names the two
// kinds of texture apart, and the picture has one kind or the other for
// as long as its pipelines last (see `reflection.rs`).

@group(3) @binding(1) var depth: texture_depth_2d;

// The depth of the picture at a pixel: the near plane's distance over the
// distance of what is drawn there, 0 where nothing is.
fn scene_depth(at: vec2<i32>) -> f32 {
    return textureLoad(depth, at, 0);
}
