// Draws brick faces. One instance is one flat face of one brick: a triangle
// or a quadrilateral whose points are corners of the brick's box. The four
// vertices of a triangle strip pick their corner out of the instance, so
// there is no vertex buffer and no mesh per shape.
//
// The instance is four u32 (see `tiles.rs`, which packs them):
//   x: low corner of the box in its tile, 6 bits an axis; then the face's
//      four corner numbers, 3 bits each, from bit 18
//   y: size x in bits 0-15, size y in bits 16-31
//   z: size z in bits 0-15
//   w: colour, red in the low byte, sRGB

struct Globals {
    view_proj: mat4x4<f32>,
    sun_proj: mat4x4<f32>,
    // the direction towards the sun
    to_sun: vec4<f32>,
}

struct Tile {
    // the tile's cells to the world: the grid's own matrix and the tile's place in it
    model: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> tile: Tile;
@group(2) @binding(0) var shadow_map: texture_depth_2d;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;

fn corner(face: vec4<u32>, vertex: u32) -> vec3<f32> {
    let which = (face.x >> (18u + 3u * vertex)) & 7u;
    let low = vec3<f32>((vec3<u32>(face.x) >> vec3<u32>(0u, 6u, 12u)) & vec3<u32>(63u));
    let size = vec3<f32>(vec3<u32>(face.y & 0xffffu, face.y >> 16u, face.z & 0xffffu));
    let unit = vec3<f32>((vec3<u32>(which) >> vec3<u32>(0u, 1u, 2u)) & vec3<u32>(1u));
    return low + size * unit;
}

fn world(face: vec4<u32>, vertex: u32) -> vec3<f32> {
    return (tile.model * vec4<f32>(corner(face, vertex), 1.0)).xyz;
}

// The exact sRGB curve: https://www.w3.org/TR/css-color-4/#color-conversion-code
fn from_srgb(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

struct Lit {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
}

@vertex
fn lit_vertex(@builtin(vertex_index) vertex: u32, @location(0) face: vec4<u32>) -> Lit {
    var out: Lit;
    out.world = world(face, vertex);
    out.clip = globals.view_proj * vec4<f32>(out.world, 1.0);
    // The strip's first three corners run anticlockwise seen from outside,
    // so their cross product looks outward. Worked out here and not from
    // screen derivatives, which flip with the target's handedness.
    let a = world(face, 0u);
    out.normal = normalize(cross(world(face, 1u) - a, world(face, 2u) - a));
    let rgba = vec4<f32>((vec4<u32>(face.w) >> vec4<u32>(0u, 8u, 16u, 24u)) & vec4<u32>(255u)) / 255.0;
    out.colour = vec4<f32>(from_srgb(rgba.rgb), rgba.a);
    return out;
}

// How much of the sun reaches a point: 1 in the open, 0 in shadow, between
// at a shadow's edge (the sampler compares four texels and blends).
fn sunlight(at: vec3<f32>, normal: vec3<f32>) -> f32 {
    // Stepping off the face along its normal keeps a face from shadowing
    // itself where the map's texels are coarser than the screen's.
    let p = globals.sun_proj * vec4<f32>(at + normal * 0.6, 1.0);
    let uv = vec2<f32>(p.x, -p.y) * 0.5 + 0.5;
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, p.z - 0.0005);
}

@fragment
fn lit_fragment(in: Lit) -> @location(0) vec4<f32> {
    let facing = max(dot(in.normal, globals.to_sun.xyz), 0.0);
    let sun = facing * sunlight(in.world, in.normal);
    // The sky lights upward faces a little more than downward ones, so the
    // sides of a brick in shadow still differ.
    let sky = 0.32 + 0.10 * in.normal.z;
    return vec4<f32>(in.colour.rgb * (sky + 0.68 * sun), in.colour.a);
}

// The shadow map: the same faces seen from the sun, depth only.
@vertex
fn shadow_vertex(@builtin(vertex_index) vertex: u32, @location(0) face: vec4<u32>) -> @builtin(position) vec4<f32> {
    return globals.sun_proj * vec4<f32>(world(face, vertex), 1.0);
}
