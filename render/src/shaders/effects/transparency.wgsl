// The faces seen through laid over the picture (see `transparency.rs`): each
// pixel reads the sum and the weights the faces were drawn into, and gives
// their average colour, as opaque as all of them together. The pass blends
// it over the picture by that opacity.
//
// `screen.wgsl` is put before this file, and not `common.wgsl`: it uses
// none of the scene's globals, and its own bindings are group 0's.

@group(0) @binding(0) var sum: texture_2d<f32>;
@group(0) @binding(1) var weights: texture_2d<f32>;

@vertex
fn through_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(screen_corner(vertex), 0.0, 1.0);
}

@fragment
fn through_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<u32>(pixel.xy);
    let total = textureLoad(sum, at, 0);
    // The sum's alpha is how much of what is behind still shows: 1 where no
    // face seen through is, and that pixel is left as it is, to the byte.
    if total.a >= 1.0 {
        discard;
    }
    // The average colour, each face's weighted by its opacity and weight.
    // A face so faint that its weight was rounded to nothing gives no
    // colour, and nearly no opacity either.
    let colour = total.rgb / max(textureLoad(weights, at, 0).r, 1.0e-8);
    return vec4<f32>(colour, 1.0 - total.a);
}
