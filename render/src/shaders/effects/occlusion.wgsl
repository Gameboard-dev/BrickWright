// Ambient occlusion: how much of the light from round the build reaches
// each point, lowered where surfaces meet, in corners and under overhangs
// (see `occlusion.rs`). The method is ground-truth ambient occlusion,
// GTAO: Jorge Jimenez, Xian-Chun Wu, Angelo Pesce and Adrian Jarabo,
// "Practical Real-Time Strategies for Accurate Indirect Occlusion",
// SIGGRAPH 2016 course notes:
// https://www.activision.com/cdn/research/Practical_Real_Time_Strategies_for_Accurate_Indirect_Occlusion_NEW%20VERSION_COLOR.pdf
//
// For each pixel of a picture half the scene's size each way, a few slices
// are cut through the point, each a plane that holds the line to the eye.
// In each slice the picture's depth is read in steps either side of the
// point, out to RADIUS in the world, and the highest point seen either way
// is its horizon. What lies between the two horizons is open sky, and the
// light from it on the point's face is worked out exactly, by the
// integral the paper gives for a face lit by the cosine of its angle. The
// slices' shares are averaged. Then `blur_fragment` averages each pixel
// with its neighbours on the same surface, and the lit pass reads the
// result (`open_at` in `common.wgsl`).
//
// `common.wgsl` and `screen.wgsl` are put before this file.

// The scene's depth and the faces' normals at half size, drawn first
// (`normal_fragment` in `brick.wgsl` and `ground_normal_fragment` in
// `ground.wgsl`), and the occlusion before it is blurred.
@group(1) @binding(0) var half_depth: texture_depth_2d;
@group(1) @binding(1) var normals: texture_2d<f32>;
@group(1) @binding(2) var unblurred: texture_2d<f32>;

// How far round a point surfaces can shade it, in microbricks: about a
// brick's width (5 microbricks) and a half, so a brick standing on a floor
// darkens the floor round its foot and an inside corner of a wall darkens
// along its length, while a hall's far wall does not darken its floor.
const RADIUS = 8.0;
// How much of RADIUS, at its far end, an occluder fades out over, so the
// shade has no edge at RADIUS.
const FALLOFF = 0.4;
// The most pixels of the half size picture RADIUS may span. Close to the
// eye a brick fills the view, and its steps would sample far apart; held
// to this, a frame costs the same however near the camera is.
const MOST_PIXELS = 48.0;
// How many slices each pixel cuts, and how many steps each side of the
// point each slice takes. Each pixel's slices are turned by a quarter of
// the angle between them from its neighbours', in a square of four, so
// that `blur_fragment`, averaging a square of sixteen, takes eight slices
// at every point.
const SLICES = 2;
const STEPS = 6;
// How far a step's point may rise above the point's own plane, as a
// cosine, and still be taken as in it: the depth read back is a little
// off, and a level floor came out a level of 255 dark everywhere.
const LEVEL_SLACK = 0.02;

@vertex
fn occlusion_vertex(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(screen_corner(vertex), 0.0, 1.0);
}

// The point of the world a pixel of the half size picture shows, at
// `depth`.
fn world_at(pixel: vec2<f32>, depth: f32) -> vec3<f32> {
    let uv = pixel / vec2<f32>(textureDimensions(half_depth));
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let at = globals.from_clip * clip;
    return at.xyz / at.w;
}

// A number from 0 to 1 that changes from pixel to pixel with no pattern
// the eye picks out: Jorge Jimenez's interleaved gradient noise, as the
// reflections use it (see `reflection.wgsl`).
fn noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// The point of the world a step lands on, at `at` in the half size
// picture, which need not be a pixel's middle. The depth is read at the
// pixel it falls in, which shows a flat face of a brick or the ground,
// and the point is where the line of sight through `at` meets that face's
// plane. Taken at the pixel's middle instead, the point lay off the
// slice's plane by up to half a pixel, as much as a quarter of the way to
// the nearest step, and a level floor shaded itself.
fn landed(at: vec2<f32>, depth: f32) -> vec3<f32> {
    let texel = floor(at) + 0.5;
    let on_face = world_at(texel, depth);
    let face = textureLoad(normals, vec2<i32>(texel), 0).xyz;
    let sight = normalize(world_at(at, depth) - globals.eye.xyz);
    let facing = dot(sight, face);
    if abs(facing) < 1.0e-3 {
        return on_face;
    }
    return globals.eye.xyz + sight * (dot(on_face - globals.eye.xyz, face) / facing);
}

// The highest a slice's horizon rises on one side, as the cosine of its
// angle from the line to the eye, starting from `low`, the cosine of the
// point's own tangent plane on that side. The steps run along `direction`
// in the picture, out to `reach` pixels.
fn horizon(centre: vec3<f32>, to_eye: vec3<f32>, pixel: vec2<f32>, direction: vec2<f32>, reach: f32, jitter: f32, low: f32) -> f32 {
    let size = vec2<f32>(textureDimensions(half_depth));
    var highest = low;
    for (var i = 0; i < STEPS; i++) {
        // Spread more closely near the point, where an occluder shades it
        // most: the square of the share of the way, and at least a pixel
        // out, so that no step reads the point itself.
        let t = (f32(i) + jitter) / f32(STEPS);
        let at = pixel + direction * max(t * t * reach, 1.0);
        if any(at < vec2<f32>(0.0)) || any(at >= size) {
            break;
        }
        let depth = textureLoad(half_depth, vec2<i32>(at), 0);
        // Nothing there: the sky, which shades nothing.
        if depth <= 0.0 {
            continue;
        }
        let towards = landed(at, depth) - centre;
        let distance = length(towards);
        let cosine = dot(towards, to_eye) / max(distance, 1.0e-4);
        let near = saturate((RADIUS - distance) / (RADIUS * FALLOFF));
        highest = max(highest, mix(low, cosine - LEVEL_SLACK, near));
    }
    return highest;
}
@fragment
fn gtao_fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = position.xy;
    let depth = textureLoad(half_depth, vec2<i32>(pixel), 0);
    if depth <= 0.0 {
        return vec4<f32>(1.0);
    }
    let normal = normalize(textureLoad(normals, vec2<i32>(pixel), 0).xyz);
    let centre = world_at(pixel, depth);
    let to_eye = normalize(globals.eye.xyz - centre);
    // How many pixels RADIUS spans here: the world across one pixel at
    // this depth.
    let across = length(world_at(pixel + vec2<f32>(1.0, 0.0), depth) - centre);
    let reach = min(RADIUS / max(across, 1.0e-6), MOST_PIXELS);
    // Too far for an occluder to cover a pixel: nothing to find.
    if reach < 1.0 {
        return vec4<f32>(1.0);
    }
    let square = vec2<u32>(pixel) & vec2<u32>(1u);
    let turn = f32(square.x + 2u * square.y) / 4.0;
    let jitter = noise(pixel);
    var open = 0.0;
    var whole = 0.0;
    for (var s = 0; s < SLICES; s++) {
        let angle = (f32(s) + turn) / f32(SLICES) * PI;
        let direction = vec2<f32>(cos(angle), sin(angle));
        // The slice's plane: the line to the eye and the world's direction
        // that the screen direction runs along at this depth.
        let along = world_at(pixel + direction, depth) - centre;
        let across_slice = normalize(along - dot(along, to_eye) * to_eye);
        let axis = normalize(cross(across_slice, to_eye));
        // The normal as the slice sees it, and its angle from the eye's
        // line, towards the slice's positive side.
        let projected = normal - axis * dot(normal, axis);
        let length_in = length(projected);
        let n = sign(dot(across_slice, projected)) * acos(saturate(dot(projected, to_eye) / max(length_in, 1.0e-4)));
        // Its cosine from the angle, not the dot product it came from: a
        // card's arccosine is a little off, and the integral below holds
        // only for the cosine of the angle it is given.
        let cos_n = cos(n);
        // Each side's horizon, from its tangent plane up.
        let low_plus = cos(n + PI * 0.5);
        let low_minus = cos(n - PI * 0.5);
        let high_plus = horizon(centre, to_eye, pixel, direction, reach, jitter, low_plus);
        let high_minus = horizon(centre, to_eye, pixel, -direction, reach, jitter, low_minus);
        // Where nothing rises above the plane, the horizon is the plane
        // itself, exactly: a card's arccosine is a little off, and through
        // it a level floor came out a level of 255 dark everywhere.
        let rise_plus = acos(clamp(high_plus, -1.0, 1.0));
        let rise_minus = -acos(clamp(high_minus, -1.0, 1.0));
        let h1 = select(n + clamp(rise_plus - n, -PI * 0.5, PI * 0.5), n + PI * 0.5, high_plus <= low_plus);
        let h0 = select(n + clamp(rise_minus - n, -PI * 0.5, PI * 0.5), n - PI * 0.5, high_minus <= low_minus);
        // The light on the face from between the horizons, by the paper's
        // integral of the cosine over each side's arc.
        let arc0 = (cos_n + 2.0 * h0 * sin(n) - cos(2.0 * h0 - n)) * 0.25;
        let arc1 = (cos_n + 2.0 * h1 * sin(n) - cos(2.0 * h1 - n)) * 0.25;
        open += length_in * (arc0 + arc1);
        // The same with nothing above the tangent plane. Averaged over
        // every slice, it is 1; over a few, it is not quite, and a level
        // floor came out a level or two of 255 dark. As a share of it, a
        // point with nothing round it is open exactly.
        whole += length_in * (cos_n + n * sin(n));
    }
    return vec4<f32>(saturate(open / max(whole, 1.0e-4)));
}

// How far apart in depth, as a share of its own, a neighbour may be and
// still be taken as the same surface by `blur_fragment`.
const SAME_SURFACE = 0.02;

// Each pixel's occlusion averaged over the square of sixteen round it, of
// the pixels on the same surface: over the four turns of the slices, so
// that each point takes eight.
@fragment
fn blur_fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let last = vec2<i32>(textureDimensions(half_depth)) - 1;
    let depth = textureLoad(half_depth, pixel, 0);
    if depth <= 0.0 {
        return vec4<f32>(1.0);
    }
    var sum = 0.0;
    var weights = 0.0;
    for (var y = -1; y <= 2; y++) {
        for (var x = -1; x <= 2; x++) {
            let at = clamp(pixel + vec2<i32>(x, y), vec2<i32>(0), last);
            let there = textureLoad(half_depth, at, 0);
            let weight = 1.0 - smoothstep(SAME_SURFACE, 2.0 * SAME_SURFACE, abs(there / depth - 1.0));
            sum += weight * textureLoad(unblurred, at, 0).r;
            weights += weight;
        }
    }
    return vec4<f32>(sum / max(weights, 1.0e-4));
}
