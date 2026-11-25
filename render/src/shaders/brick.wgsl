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
    // How far the point is from each edge of its face: 0 on the edge, 1 at
    // the far side. A triangle uses three; its fourth stays 1.
    @location(3) rim: vec4<f32>,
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
    // A triangle repeats its third corner as the strip's fourth.
    let triangle = ((face.x >> 24u) & 7u) == ((face.x >> 27u) & 7u);
    let across = f32(vertex & 1u);
    let along = f32(vertex >> 1u);
    if triangle {
        out.rim = vec4<f32>(f32(vertex == 0u), f32(vertex == 1u), f32(vertex >= 2u), 1.0);
    } else {
        out.rim = vec4<f32>(across, along, 1.0 - across, 1.0 - along);
    }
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

// The lights, as the old editor had them: a warm sun that casts shadows, a
// weak blue light from the other side so that faces turned from the sun
// still differ from one another, and a little light from everywhere so that
// nothing is black. Each is a colour times a strength, in linear light.
const SUN = vec3<f32>(2.6, 2.44, 2.2);
const FILL = vec3<f32>(0.33, 0.38, 0.55);
const TO_FILL = vec3<f32>(-0.754, 0.538, 0.377);
const AMBIENT = 0.32;
// The dark line round every face, which shows where one brick ends and the
// next begins: how dark, and how wide in pixels.
const LINE_SHADE = 0.28;
const LINE_WIDTH = 1.3;

// Brings light of any strength into the 0 to 1 a screen shows, keeping
// contrast in the middle and rolling off the bright end.
// https://knarkowicz.wordpress.com/2016/01/06/aces-filmic-tone-mapping-curve/
fn tone_map(c: vec3<f32>) -> vec3<f32> {
    return saturate((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14));
}

@fragment
fn lit_fragment(in: Lit) -> @location(0) vec4<f32> {
    // A matt surface returns a light's strength times the cosine of its
    // angle, over pi.
    let sun = max(dot(in.normal, globals.to_sun.xyz), 0.0) * sunlight(in.world, in.normal);
    let fill = max(dot(in.normal, TO_FILL), 0.0);
    var lit = in.colour.rgb * ((SUN * sun + FILL * fill) / 3.14159 + AMBIENT);
    // A little darker underneath, as under an open sky.
    lit *= mix(0.72, 1.0, in.normal.z * 0.5 + 0.5);
    // The line: dark within LINE_WIDTH pixels of the nearest edge.
    let pixel = fwidth(in.rim);
    let inside = smoothstep(pixel * (LINE_WIDTH - 0.5), pixel * (LINE_WIDTH + 0.5), in.rim);
    let line = 1.0 - min(min(inside.x, inside.y), min(inside.z, inside.w));
    // A face only a few pixels across would be all line, and a distant
    // lawn would turn dark. The line fades out as the face shrinks: gone
    // when the face is under about three pixels across.
    let small = smoothstep(0.1, 0.35, max(max(pixel.x, pixel.y), max(pixel.z, pixel.w)));
    lit *= mix(1.0, LINE_SHADE, line * (1.0 - small));
    return vec4<f32>(tone_map(lit), in.colour.a);
}

// The shadow map: the same faces seen from the sun, depth only.
@vertex
fn shadow_vertex(@builtin(vertex_index) vertex: u32, @location(0) face: vec4<u32>) -> @builtin(position) vec4<f32> {
    return globals.sun_proj * vec4<f32>(world(face, vertex), 1.0);
}
