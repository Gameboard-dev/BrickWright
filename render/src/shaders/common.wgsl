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
    // y: the distance from the eye to the nearest tile seen through in view,
    // which the weights of faces seen through are measured from (`weight` in
    // `brick.wgsl`).
    look: vec4<f32>,
    // rgb: the sky's colour behind everything, in linear light.
    sky: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(2) @binding(0) var shadow_map: texture_depth_2d;

// Whether bricks cast shadows: whether a shadow map is drawn to read. It is
// fixed when the pipelines are made, which they are again when the setting
// changes, so that with no shadows the read is not in the compiled shader
// at all. Windows' software renderer, WARP, makes the read with the branch
// round it skipped or not: a uniform flag in the frame's globals left the
// ground's read in, at 120 ms a frame at 1600 by 900 (see `docs/renderer.md`).
// https://www.w3.org/TR/WGSL/#override-decls
override shadows: bool;
// Whether plastic shows its sheen, the light its surface reflects (see
// `plastic` in `materials.wgsl`), a Graphics setting. Off by default on the
// software renderers, where it made a frame of a plastic cube filling the
// view 6 ms longer on WARP, 17 ms where it took 11; off, plastic is lit as
// a matt surface.
override sheen: bool;
// Whether the light from round the build is lowered where surfaces meet,
// by the ambient occlusion drawn before the picture (see `occlusion.rs`).
// Off, `open_at` reads nothing.
override occlusion: bool;

// The ambient occlusion and the depth it was worked out at, half the
// scene's size each way (see `occlusion.wgsl`); one texel each when there
// is none.
@group(2) @binding(1) var occlusion_map: texture_2d<f32>;
@group(2) @binding(2) var occlusion_depth: texture_depth_2d;

// How far apart in depth, as a share of a pixel's own, a texel of the
// occlusion may be and still be taken as the same surface, at the least:
// more where the surface slants away, as a floor far off does.
const SAME_DEPTH = 0.01;

// How much of the light from round the build reaches the point drawn at
// `pixel` of the scene at `depth`: 1 in the open, less in corners. The
// occlusion is half the scene's size, so each pixel blends the four texels
// round it, each by how near it is and only where it is on the same
// surface, so that a brick's occlusion does not spill onto the floor seen
// past its edge. Where none of the four is, it takes the four as they are.
fn open_at(pixel: vec2<f32>, depth: f32) -> f32 {
    if !occlusion {
        return 1.0;
    }
    let last = vec2<i32>(textureDimensions(occlusion_map)) - 1;
    let at = pixel * 0.5 - 0.5;
    let low = vec2<i32>(floor(at));
    let part = at - floor(at);
    // A floor seen edge on changes depth fast across a pixel: as same a
    // surface as its own slope across two pixels allows.
    let slack = max(SAME_DEPTH, 3.0 * fwidth(depth) / max(depth, 1.0e-9));
    var sum = 0.0;
    var weights = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let corner = vec2<u32>(k & 1u, k >> 1u);
        let texel = clamp(low + vec2<i32>(corner), vec2<i32>(0), last);
        let near = select(1.0 - part, part, corner == vec2<u32>(1u));
        let there = textureLoad(occlusion_depth, texel, 0);
        let same = 1.0 - smoothstep(slack, 2.0 * slack, abs(there / max(depth, 1.0e-9) - 1.0));
        let weight = near.x * near.y * (same + 1.0e-3);
        sum += weight * (1.0 - textureLoad(occlusion_map, texel, 0).r);
        weights += weight;
    }
    // Averaged as how much is shut out, so that four texels open
    // everywhere give 1 exactly, where an average of the open shares
    // rounded a level floor a level of 255 darker here and there.
    return 1.0 - sum / max(weights, 1.0e-6);
}

// How much of the sun reaches a point: 1 in the open, 0 in shadow, between
// at a shadow's edge (`lit_share` compares four texels and blends).
fn sunlight(at: vec3<f32>, normal: vec3<f32>) -> f32 {
    if !shadows {
        return 1.0;
    }
    // Stepping off the face along its normal keeps a face from shadowing
    // itself where the map's texels are coarser than the screen's.
    let p = globals.sun_proj * vec4<f32>(at + normal * 0.6, 1.0);
    let uv = vec2<f32>(p.x, -p.y) * 0.5 + 0.5;
    if soft_shadows {
        return soft_sunlight(uv, p.z - 0.0005);
    }
    return lit_share(uv, p.z - 0.0005);
}

// How much of the sun reaches the point at `uv` in the shadow map, `depth`
// deep: the four texels round it are each compared with the point, 1 where
// the point is no deeper and so lit, and the four blended by how near each
// is. This is what a comparison sampler with linear filtering gives, read
// with `textureLoad`. Windows' software renderer, WARP, took about 150 ms
// a frame at 1600 by 900 over every pixel's `textureSampleCompareLevel`,
// and takes about 4 ms over these four loads; egui's shader reads its
// textures the same way for the same reason (see `docs/renderer.md`).
fn lit_share(uv: vec2<f32>, depth: f32) -> f32 {
    let last = vec2<i32>(textureDimensions(shadow_map)) - 1;
    let at = uv * vec2<f32>(last + 1) - 0.5;
    let low = vec2<i32>(floor(at));
    let part = at - floor(at);
    var lit: array<f32, 4>;
    for (var k = 0; k < 4; k++) {
        let texel = clamp(low + vec2<i32>(k & 1, k >> 1u), vec2<i32>(0), last);
        lit[k] = select(0.0, 1.0, depth <= textureLoad(shadow_map, texel, 0));
    }
    return mix(mix(lit[0], lit[1], part.x), mix(lit[2], lit[3], part.x), part.y);
}

// Whether shadows are soft: sharp near what casts them and softer
// farther away, as the sun's are. Only with `shadows`. Fixed when the
// pipelines are made, as `shadows` is, so that with it off `sunlight` is
// what it was without it.
override soft_shadows: bool;

// How wide the sun is taken to be, as the tangent of half the angle it
// spans: a shadow's soft edge is as wide as twice this times the distance
// from what casts it. The sun spans 0.53°, and Unreal's directional light
// is that wide unless set; but then a shadow 25 microbricks from what
// casts it was a quarter of a microbrick soft, finer than the shadow map's
// texels, a third of a microbrick on a large build. Four times as wide,
// 2.1°, as the sun through a little haze, softens that shadow over a
// microbrick and the shadow of a tower 100 tall over four.
const SUN_SPREAD = 0.0185;
// The softest a shadow's edge is drawn, in microbricks, which bounds how
// far round a point the map is searched.
const SOFTEST = 6.0;
// How many texels of the map are read to find what casts the shadow, and
// then how many times it is compared to blend the soft edge: points of a
// disc. Where the search finds nothing that shades the point, or finds
// only that, the point is far from a shadow's edge, and the plain shadow
// is taken without the blend: with the blend everywhere, a frame of the
// 1.6 million brick landscape took 7.6 ms where it takes 6.1 (3.5 without
// soft shadows). Comparing the map at five points first, to skip the
// search too where all five agreed, made that frame 6.3 ms: the
// landscape's turf is mostly near some shadow's edge.
const SEARCH_TAPS = 8;
const SOFT_TAPS = 16;

// A point of a disc of radius 1: the `i`th of `count`, spread evenly by the
// golden angle, as sunflower seeds are.
// Helmut Vogel, "A better way to construct the sunflower head",
// Mathematical Biosciences 44, 1979:
// https://doi.org/10.1016/0025-5564(79)90080-4
fn disc(i: i32, count: i32) -> vec2<f32> {
    let radius = sqrt((f32(i) + 0.5) / f32(count));
    let angle = f32(i) * 2.39996323;
    return vec2<f32>(cos(angle), sin(angle)) * radius;
}

// Percentage-closer soft shadows: Randima Fernando, "Percentage-Closer Soft
// Shadows", SIGGRAPH 2005 sketch,
// https://developer.download.nvidia.com/shaderlibrary/docs/shadow_PCSS.pdf .
// First the map is read round the point to find how far, on average, what
// shades it stands from it towards the sun. The farther, the wider the
// shadow's soft edge there, by the sun's width. Then the map is compared
// with the point over a disc that wide, and the share of it that is lit is
// how much of the sun reaches the point. `uv` and `depth` are the point in
// the map, as `sunlight` found them.
fn soft_sunlight(uv: vec2<f32>, depth: f32) -> f32 {
    // The map is orthographic: a microbrick across is this much of it, and
    // a microbrick towards the sun this much of its depth.
    // A row of the matrix is how one of the map's axes changes with the
    // world; the view is turned, not stretched, so its length is the
    // scale. Across, the map's -1 to 1 is 0 to 1 of a texture.
    let m = globals.sun_proj;
    let across = length(vec3<f32>(m[0].x, m[1].x, m[2].x)) * 0.5;
    let deep = length(vec3<f32>(m[0].z, m[1].z, m[2].z));
    let texels = vec2<f32>(textureDimensions(shadow_map));
    // The disc is the same at every pixel. Turned from pixel to pixel, its
    // few points blended into a grain that showed as specks in every soft
    // edge; the same everywhere, each of them a blend of four texels by
    // `lit_share`, they make a smooth edge.
    // What shades the point, within the widest soft edge.
    let search = SOFTEST * 0.5 * across;

    var blockers = 0.0;
    var found = 0.0;
    for (var i = 0; i < SEARCH_TAPS; i++) {
        let tap = uv + disc(i, SEARCH_TAPS) * search;
        let texel = clamp(vec2<i32>(tap * texels), vec2<i32>(0), vec2<i32>(texels) - 1);
        let there = textureLoad(shadow_map, texel, 0);
        if there < depth {
            blockers += there;
            found += 1.0;
        }
    }
    // Nothing found shades it, or nothing found does not: the plain
    // shadow, as with soft shadows off. Taken as 1 or 0, a corner of a
    // small brick that the search's few points missed showed as a lit
    // speck in its shadow.
    if found == 0.0 || found == f32(SEARCH_TAPS) {
        return lit_share(uv, depth);
    }
    // How far what shades it is, in microbricks, and how wide the soft
    // edge is there: at least a texel, as the plain shadow's is.
    let distance = (depth - blockers / found) / deep;
    let soft = clamp(2.0 * SUN_SPREAD * distance, 0.0, SOFTEST) * across;
    let radius = max(soft * 0.5, 1.0 / texels.x);
    var lit = 0.0;
    for (var i = 0; i < SOFT_TAPS; i++) {
        let tap = uv + disc(i, SOFT_TAPS) * radius;
        lit += lit_share(tap, depth);
    }
    return lit / f32(SOFT_TAPS);
}

// The sun: a warm light that casts shadows, as a colour times a strength,
// in linear light.
const SUN = vec3<f32>(2.6, 2.44, 2.2);
// Pi, to the places the lights were tuned with.
const PI = 3.14159;

// The world round the build as light, seen along `direction`: what lights
// every face that the sun does not, and what a mirror shows of what is off
// the screen. Worked out, not read from a texture: a sky pale at the
// horizon and deep blue overhead, and below the horizon ground that
// darkens downwards. The view's own sky is one colour, but a mirror of one
// colour showed every face turned up alike, a clear glass ball where the
// game's metal sphere shows each face a different brightness.
const ZENITH = vec3<f32>(0.04, 0.12, 0.50);
const HORIZON = vec3<f32>(0.55, 0.70, 0.95);
const BELOW_HORIZON = vec3<f32>(0.20, 0.22, 0.27);
const NADIR = vec3<f32>(0.05, 0.06, 0.08);
fn environment(direction: vec3<f32>) -> vec3<f32> {
    let up = direction.z;
    if up >= 0.0 {
        return mix(HORIZON, ZENITH, sqrt(up));
    }
    return mix(BELOW_HORIZON, NADIR, sqrt(-up));
}

// The light `environment` sheds on a matt face, from the whole half of
// the world the face looks at. It depends only on how far the face looks
// up, as the environment does only on how far a direction looks up. It is
// worked out as Ravi Ramamoorthi and Pat Hanrahan do for any surroundings
// ("An Efficient Representation for Irradiance Environment Maps",
// SIGGRAPH 2001, https://graphics.stanford.edu/papers/envmap/): the
// surroundings as a sum of the first three Legendre polynomials of the
// height t of a direction (1, t, and (3t² - 1) / 2), each weighted by how
// much of it a face's cosine lets through (1, 2/3 and 1/4). They found
// that this is within a few percent of the exact light for any
// surroundings; here, for a face looking straight up, it is within 3%.
// The weights of the polynomials are worked out below from the colours
// above, so the two cannot drift apart.
//
// The integrals of the sky over t from 0 to 1, of 1, t and t²: the sky is
// HORIZON + (ZENITH - HORIZON) √t, whose integrals are those of 1, √t,
// t, t√t, t² and t²√t, 1, 2/3, 1/2, 2/5, 1/3 and 2/7.
const SKY_0 = HORIZON / 3.0 + ZENITH * (2.0 / 3.0);
const SKY_1 = HORIZON * 0.1 + ZENITH * 0.4;
const SKY_2 = HORIZON / 21.0 + ZENITH * (2.0 / 7.0);
// The same of the ground below, over t from -1 to 0, where t^k's integral
// takes the sign of (-1)^k.
const GROUND_0 = BELOW_HORIZON / 3.0 + NADIR * (2.0 / 3.0);
const GROUND_1 = -(BELOW_HORIZON * 0.1 + NADIR * 0.4);
const GROUND_2 = BELOW_HORIZON / 21.0 + NADIR * (2.0 / 7.0);
// The integrals of the whole of it against each polynomial, and from them
// the light: each polynomial's weight is (2l + 1) / 2 times its integral,
// times what a face lets through of it.
const ROUND_0 = SKY_0 + GROUND_0;
const ROUND_1 = SKY_1 + GROUND_1;
const ROUND_2 = (3.0 * (SKY_2 + GROUND_2) - ROUND_0) * 0.5;
fn irradiance(normal: vec3<f32>) -> vec3<f32> {
    let t = normal.z;
    return ROUND_0 * 0.5 + ROUND_1 * t + ROUND_2 * (5.0 / 16.0) * (3.0 * t * t - 1.0);
}

// The light the surroundings shed on a matt face, as `irradiance`, but
// with less of its blue and stronger. All of the environment's blue made
// a white sphere's shaded side and the ground in shadow deep blue: its
// sky is that blue so that a mirror shows which way it faces. A third of
// it keeps a face that looks up as much bluer than one that looks down as
// the old editor's blue fill light made it (blue 1.6 times red). The
// strength makes a face that looks sideways as bright as the old editor's
// light from everywhere made it.
const SKY_TINT = 0.3;
const SKY_STRENGTH = 1.3;
fn sky_light(normal: vec3<f32>) -> vec3<f32> {
    let light = irradiance(normal);
    return mix(vec3<f32>(luminance(light)), light, SKY_TINT) * SKY_STRENGTH;
}

// The light on a matt surface facing `normal`, as a share of its colour:
// the sun's, by the cosine of its angle, over pi; and the surroundings'
// (`sky_light`). `sun` is how much of the sun reaches it, and `open` how
// much of the surroundings, which ambient occlusion lowers in corners.
fn matt(normal: vec3<f32>, sun: f32, open: f32) -> vec3<f32> {
    let sunlit = max(dot(normal, globals.to_sun.xyz), 0.0) * sun;
    return SUN * sunlit / PI + sky_light(normal) * open;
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
