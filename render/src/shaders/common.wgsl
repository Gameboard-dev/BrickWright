// What the scene's shaders share (the bricks', the ground's and the
// marks'): the frame's globals, the shadow map, the lights, the tone curve
// and the sRGB curve. This file is put before each of theirs when the
// shaders are made (see `pipelines.rs`).

struct Globals {
    view_proj: mat4x4<f32>,
    sun_proj: mat4x4<f32>,
    // the direction towards the sun
    to_sun: vec4<f32>,
    // the screen back to the world: the inverse of `view_proj`
    from_clip: mat4x4<f32>,
    // where the camera is
    eye: vec4<f32>,
    // x: the size of the ground's grid cells in microbricks, 0 for no grid.
    // yz: the size of the scene in pixels.
    grid: vec4<f32>,
    // x: how far through the minute what moves repeats in the frame is,
    // from 0 to 1, which moves a hologram's bands (`Renderer::time`); fixed
    // in pictures drawn with no window, so that they are the same each time.
    look: vec4<f32>,
    // rgb: the sky's colour behind everything, in linear light.
    sky: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(2) @binding(0) var shadow_map: texture_depth_2d;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;

// Whether bricks cast shadows: whether a shadow map is drawn to read. It is
// fixed when the pipelines are made, which they are again when the setting
// changes, so that with no shadows the read is not in the compiled shader
// at all. Windows' software renderer, WARP, makes the read with the branch
// round it skipped or not: a uniform flag in the frame's globals left the
// ground's read in, at 120 ms a frame at 1600 by 900 (see `docs/renderer.md`).
// https://www.w3.org/TR/WGSL/#override-decls
override shadows: bool;
// Whether plastic shows its sheen, the light its surface reflects (see
// `plastic` in `materials.wgsl`). Off on the software renderers, where it
// made a frame of a plastic cube filling the view 6 ms longer on WARP,
// 17 ms where it took 11; there plastic is lit as a matt surface.
override sheen: bool;

// How much of the sun reaches a point: 1 in the open, 0 in shadow, between
// at a shadow's edge (the sampler compares four texels and blends).
fn sunlight(at: vec3<f32>, normal: vec3<f32>) -> f32 {
    if !shadows {
        return 1.0;
    }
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
// Pi, to the places the lights were tuned with.
const PI = 3.14159;

// The light on a matt surface facing `normal`, as a share of its colour:
// each light's strength times the cosine of its angle, over pi, and the
// light from everywhere. `sun` is how much of the sun reaches it.
fn matt(normal: vec3<f32>, sun: f32) -> vec3<f32> {
    let sunlit = max(dot(normal, globals.to_sun.xyz), 0.0) * sun;
    let fill = max(dot(normal, TO_FILL), 0.0);
    return (SUN * sunlit + FILL * fill) / PI + AMBIENT;
}

// How bright light of colour `c` looks: the weights of the sRGB primaries
// in luminance, ITU-R BT.709.
// https://www.itu.int/rec/R-REC-BT.709
fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// A colour as a screen shows it, in sRGB, as light: the exact sRGB curve.
// https://www.w3.org/TR/css-color-4/#color-conversion-code
fn from_srgb(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}
// Brings light of any strength into the 0 to 1 a screen shows, keeping
// contrast in the middle and rolling off the bright end.
// https://knarkowicz.wordpress.com/2016/01/06/aces-filmic-tone-mapping-curve/
fn tone_map(c: vec3<f32>) -> vec3<f32> {
    return saturate((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14));
}

// The light that `tone_map` shows as `y`: what a picture's colour was as
// light, so that light seen in a mirror is added to light before the
// curve, as light is. The curve is a ratio of two quadratics, so its
// inverse is the root of one: (2.43 y - 2.51) c² + (0.59 y - 0.03) c +
// 0.14 y = 0. The curve tops out at about 1.03, so 1 is about 7.2.
fn untone(y: vec3<f32>) -> vec3<f32> {
    let v = clamp(y, vec3<f32>(0.0), vec3<f32>(0.999));
    let a = 2.43 * v - 2.51;
    let b = 0.59 * v - 0.03;
    let c = 0.14 * v;
    return (-b - sqrt(b * b - 4.0 * a * c)) / (2.0 * a);
}

// The same for a point that may lie outside the shadow map, as the ground
// far from every brick does: out there nothing shadows it.
fn sunlight_or_open(at: vec3<f32>, normal: vec3<f32>) -> f32 {
    let p = globals.sun_proj * vec4<f32>(at, 1.0);
    if (any(abs(p.xy) > vec2<f32>(1.0)) || p.z > 1.0 || p.z < 0.0) {
        return 1.0;
    }
    return sunlight(at, normal);
}
