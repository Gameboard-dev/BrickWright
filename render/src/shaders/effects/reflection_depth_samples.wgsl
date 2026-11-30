// The picture's depth for `reflection.wgsl`, where it is drawn with several
// samples a pixel (see `reflection_depth_one.wgsl`).

@group(3) @binding(1) var depth: texture_depth_multisampled_2d;

// The depth of the picture at a pixel, from its first sample: the near
// plane's distance over the distance of what is drawn there, 0 where
// nothing is. One sample is enough for a ray to find what it meets, and
// no texture of depth can be averaged as colours are.
fn scene_depth(at: vec2<i32>) -> f32 {
    return textureLoad(depth, at, 0);
}
