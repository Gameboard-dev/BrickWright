// What a metal face reflects of the picture: screen-space reflections
// (see `reflection.rs`).
//
// A metal face mirrors what is round it, and most of what it could mirror
// is already in the picture of everything else, with its depth. So each
// pixel of a metal face follows its mirror ray across the picture, step
// by step. Where the ray first passes just behind what the picture shows
// there, it has hit that, and the face shows its colour. Where the ray
// leaves the picture, or meets nothing, the face shows what is off the
// screen instead: the sky, or the ground below the horizon (`environment`
// in `materials.wgsl`).
//
// The ray is followed in steps across the screen, not through the world,
// and its distance from the eye is worked out at each step from one over
// that distance, which changes evenly across the screen. That is the
// method of Morgan McGuire and Michael Mara, "Efficient GPU Screen-Space
// Ray Tracing", Journal of Computer Graphics Techniques 3(4), 2014:
// https://jcgt.org/published/0003/04/04/ . Here the steps are spread
// evenly along the ray's line on the screen, at most `steps` of them, one
// a pixel at the most, which is simpler than their walk from pixel to
// pixel; the step where the ray first passed behind the picture is then
// halved REFINE times to find where it did.
//
// Two passes use this file, and both draw only the faces of materials
// that reflect (`reflecting_vertex`). The first follows the rays at half
// the picture's size each way, a quarter of its pixels
// (`trace_fragment`). The second draws the metal faces at the picture's
// size, each pixel reading the reflections of the four traced pixels
// nearest it (`metal_fragment`). Neither has a depth buffer of its own:
// each pixel compares its depth with the picture's, which is read as a
// texture (`shown_here`).
//
// `common.wgsl`, `materials.wgsl`, `brick.wgsl` and one of
// `reflection_depth_one.wgsl` and `reflection_depth_samples.wgsl`, which say how the picture's
// depth is read (`scene_depth`), are put before this file.

// The most steps a ray takes across the picture, set when the pipeline is
// made: fewer where the processor draws.
override steps: u32;
// How many times the step where the ray first passed behind the picture
// is halved, to find where it did.
const REFINE = 4;
// How thick what the picture shows is taken to be, as a share of its
// distance from the eye: a ray passing further behind it than that, and
// than its own last step, passed behind it and did not hit it.
const THICKNESS = 0.04;
// How much of the picture's edge a reflection fades out over, as a share
// of the picture's size, so that a reflection does not end in a line.
const EDGE_FADE = 0.08;
// The materials that reflect, one bit each by number: those of
// `brickwright_core::brick::LOOKS` with `reflects`, which a test in
// `pipelines.rs` checks this against.
const REFLECTING = 16u;

// The picture of everything, as the bricks' pass drew it, for the trace;
// the traced reflections and how they are read, for the faces.
@group(3) @binding(0) var picture: texture_2d<f32>;
@group(3) @binding(2) var traced: texture_2d<f32>;

// The faces of materials that reflect, as the bricks' pass draws them;
// every other face is moved behind the eye, all four corners to one point,
// so it covers no pixel and costs nothing past its corners.
@vertex
fn reflecting_vertex(@builtin(vertex_index) vertex: u32, @location(0) face: vec4<u32>) -> Lit {
    var out = lit(vertex, face);
    if !one_of(out.material, REFLECTING) {
        out.clip = LEFT_OUT;
    }
    return out;
}

// Whether a point of a face at `depth` is what the picture shows at pixel
// `at`: nothing nearer covers it. Depth is reversed, greater nearer. The
// face was drawn into the picture by the same corners, but one pixel of
// the picture may hold its depth a little off where the point is, so the
// face's own change in depth across a pixel, `slope`, is allowed.
fn shown_here(depth: f32, slope: f32, at: vec2<i32>) -> bool {
    return depth * (1.0 + 1.0e-5) + slope >= scene_depth(at);
}

// Each pixel's place in the picture is where its clip-space point lands.
fn on_screen(clip: vec4<f32>, size: vec2<f32>) -> vec2<f32> {
    return (vec2<f32>(clip.x, -clip.y) / clip.w * 0.5 + 0.5) * size;
}

// A number from 0 to 1 that changes from pixel to pixel with no pattern
// the eye picks out, to start each pixel's steps a little apart: steps all
// in step would show as bands. Jorge Jimenez's interleaved gradient noise,
// "Next Generation Post Processing in Call of Duty: Advanced Warfare",
// SIGGRAPH 2014: https://www.iryoku.com/next-generation-post-processing-in-call-of-duty-advanced-warfare
fn interleaved(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// How far from the eye what the picture shows at `at` is, from its depth.
fn seen_at(at: vec2<f32>, near: f32) -> f32 {
    return near / max(scene_depth(vec2<i32>(at)), 1.0e-9);
}

// What the ray from `origin` along `direction` meets in the picture: its
// colour as the screen shows it, times how sure the hit is, and in w how
// sure, from 0 (no hit) to 1. `pixel` is the pixel the ray starts from.
fn trace(origin: vec3<f32>, direction: vec3<f32>, pixel: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let start = globals.view_proj * vec4<f32>(origin, 1.0);
    // The projection puts the near plane's distance in every point's z
    // (`Camera::view_proj`), and depth is that over the point's distance.
    let near = start.z;
    // Far enough to cross the view; cut short where it would come nearer
    // the eye than twice the near plane, where the screen has no room.
    var reach = max(length(origin - globals.eye.xyz), 16.0) * 4.0;
    var end = globals.view_proj * vec4<f32>(origin + direction * reach, 1.0);
    if end.w < near * 2.0 {
        reach *= (start.w - near * 2.0) / (start.w - end.w);
        end = globals.view_proj * vec4<f32>(origin + direction * reach, 1.0);
    }
    let a = on_screen(start, size);
    let far = on_screen(end, size);
    // Cut where the line leaves the picture, so that every step is on it:
    // the steps then lie as close as they can.
    let run = far - a;
    let exits = select((size - a) / run, -a / run, run < vec2<f32>(0.0));
    let leave = min(1.0, min(select(1.0, exits.x, abs(run.x) > 1.0e-6), select(1.0, exits.y, abs(run.y) > 1.0e-6)));
    // A hair short of the edge, so that the last step is on the picture.
    let cut = leave * 0.999;
    let b = mix(a, far, cut);
    let inverse = vec2<f32>(1.0 / start.w, mix(1.0 / start.w, 1.0 / end.w, cut));
    let count = min(steps, u32(length(b - a)) + 1u);
    let jitter = interleaved(pixel);
    var before = 0.0;
    for (var i = 1u; i <= count; i++) {
        let t = (f32(i) - 1.0 + jitter) / f32(count);
        let at = mix(a, b, t);
        if any(at < vec2<f32>(0.0)) || any(at >= size) {
            break;
        }
        let ray = 1.0 / mix(inverse.x, inverse.y, t);
        let seen = seen_at(at, near);
        let step = abs(ray - 1.0 / mix(inverse.x, inverse.y, before));
        if ray > seen && ray < seen * (1.0 + THICKNESS) + step {
            // Narrowed down between the last step in front and this one.
            var low = before;
            var high = t;
            for (var k = 0; k < REFINE; k++) {
                let middle = (low + high) * 0.5;
                let behind = 1.0 / mix(inverse.x, inverse.y, middle) > seen_at(mix(a, b, middle), near);
                low = select(middle, low, behind);
                high = select(high, middle, behind);
            }
            let hit = mix(a, b, high);
            let margin = min(hit, size - hit) / size;
            let sure = smoothstep(0.0, EDGE_FADE, min(margin.x, margin.y));
            return vec4<f32>(textureLoad(picture, vec2<i32>(hit), 0).rgb * sure, sure);
        }
        before = t;
    }
    return vec4<f32>(0.0);
}

// The first pass: what each pixel of a metal face mirrors, at half the
// picture's size.
@fragment
fn trace_fragment(in: Lit) -> @location(0) vec4<f32> {
    let slope = fwidth(in.clip.z);
    let size = vec2<i32>(textureDimensions(picture));
    let at = min(vec2<i32>(in.clip.xy * 2.0), size - 1);
    if !shown_here(in.clip.z, slope, at) {
        discard;
    }
    // Metal at 10 mirrors no picture (see `metal`), so its rays are not
    // followed.
    if in.intensity >= 10.0 {
        return vec4<f32>(0.0);
    }
    // Started a hair off the face, so that the face does not hit itself.
    let origin = in.world + in.normal * 0.01;
    return trace(origin, mirrored(in), in.clip.xy);
}

// The second pass: each metal face at the picture's size, mirroring what
// the first pass found, and what is off the screen where it found nothing.
@fragment
fn metal_fragment(in: Lit) -> @location(0) vec4<f32> {
    let slope = fwidth(in.clip.z);
    let given = lighting(in, open_at(in.clip.xy, in.clip.z));
    if !shown_here(in.clip.z, slope, vec2<i32>(in.clip.xy)) {
        discard;
    }
    let found = traced_at(in.clip.xy);
    // The traced colour was weighed by how sure the hit is; the rest is
    // what is off the screen. Both as light, before the tone curve.
    let hit = untone(found.rgb / max(found.a, 1.0e-4));
    let light = hit * found.a + environment(mirrored(in)) * (1.0 - found.a);
    let shown = metal(in, given, light);
    return vec4<f32>(sliced(shown.colour, in.local), 1.0);
}

// The traced reflections at a pixel of the picture, blended from the four
// traced pixels round it, each of which covers two of the picture's each
// way. Blended here from four plain reads: a filtered read of a texture
// cost Windows' software renderer ten times what this does.
fn traced_at(pixel: vec2<f32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(traced)) - 1;
    let at = pixel * 0.5 - 0.5;
    let low = vec2<i32>(floor(at));
    let part = at - floor(at);
    let read = array<vec4<f32>, 4>(
        textureLoad(traced, clamp(low, vec2<i32>(0), last), 0),
        textureLoad(traced, clamp(low + vec2<i32>(1, 0), vec2<i32>(0), last), 0),
        textureLoad(traced, clamp(low + vec2<i32>(0, 1), vec2<i32>(0), last), 0),
        textureLoad(traced, clamp(low + vec2<i32>(1, 1), vec2<i32>(0), last), 0),
    );
    return mix(mix(read[0], read[1], part.x), mix(read[2], read[3], part.x), part.y);
}
