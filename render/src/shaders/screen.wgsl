// One triangle that covers the screen, for a pass that works out each
// pixel on its own and has no faces to draw: the corner of vertex 0, 1 or
// 2, at (-1, -1), (3, -1) and (-1, 3) in clip space. Put before each
// shader that draws so (see `pipelines.rs` and `post.rs`).
fn screen_corner(vertex: u32) -> vec2<f32> {
    return vec2<f32>(f32(vertex & 1u), f32(vertex >> 1u)) * 4.0 - 1.0;
}
