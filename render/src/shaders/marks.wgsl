// Draws marks over the scene: the lines of rulers and the dots on a form.
//
// A mark is a line between two points of the world, a number of pixels
// wide whatever its distance, with round ends. A dot is a line of no
// length, and is shaded as a ball. Marks are drawn after the bricks and
// tested against their depths, so the card finds the part of a mark that
// is behind a brick, a pixel at a time, with the same arithmetic that
// hides one brick behind another. Nothing is worked out per brick.
//
// The marks are drawn twice. The first time keeps the pixels in front of
// every brick. The second keeps the pixels of balls behind a brick, and
// draws them dark, so that a dot behind its form is seen to be behind it.
//
// `common.wgsl` is put before this file, for the globals.

// How far a mark is brought towards the eye before its depth is tested, in
// microbricks. A mark lies on a face of its form, and must not be hidden
// by the face it lies on.
const LIFT = 0.5;
// The nearest a mark's end may be to the eye's own plane. An end behind
// the eye is brought forward to here along the mark.
const NEAR = 0.01;

struct Mark {
    // xyz: one end, in the world. w: half the mark's width, in pixels.
    @location(0) start: vec4<f32>,
    // xyz: the other end. w: 1 for a ball, 0 for a flat line.
    @location(1) finish: vec4<f32>,
    // Its colour, in linear light, and how opaque it is.
    @location(2) colour: vec4<f32>,
}

struct Drawn {
    @builtin(position) position: vec4<f32>,
    // The mark's two ends, in pixels.
    @location(0) @interpolate(flat) ends: vec4<f32>,
    @location(1) @interpolate(flat) colour: vec4<f32>,
    // x: half the mark's width in pixels. y: 1 for a ball.
    @location(2) @interpolate(flat) kind: vec2<f32>,
}

// A point of the world on the screen, brought towards the eye.
fn lifted(at: vec3<f32>) -> vec4<f32> {
    let nearer = at + normalize(globals.eye.xyz - at) * LIFT;
    return globals.view_proj * vec4<f32>(nearer, 1.0);
}

// A point of the screen in pixels, from the top left.
fn pixels(clip: vec4<f32>) -> vec2<f32> {
    return (clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5) * globals.grid.yz;
}

@vertex
fn mark_vertex(@builtin(vertex_index) vertex: u32, mark: Mark) -> Drawn {
    var a = lifted(mark.start.xyz);
    var b = lifted(mark.finish.xyz);
    var out: Drawn;
    if (a.w < NEAR && b.w < NEAR) {
        // Wholly behind the eye: put where nothing is drawn.
        out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    // An end behind the eye is brought to just in front of it. Before the
    // division by w, a line is straight, so this is a plain mix.
    if (a.w < NEAR) {
        a = mix(a, b, (NEAR - a.w) / (b.w - a.w));
    } else if (b.w < NEAR) {
        b = mix(b, a, (NEAR - b.w) / (a.w - b.w));
    }
    let start = pixels(a);
    let finish = pixels(b);
    let span = distance(start, finish);
    var along = vec2<f32>(1.0, 0.0);
    if (span > 1e-4) {
        along = (finish - start) / span;
    }
    let across = vec2<f32>(-along.y, along.x);
    // Four corners of a box round the mark: bit 0 chooses the end, bit 1
    // the side. A pixel of margin holds the soft edge.
    let end = f32(vertex & 1u);
    let side = f32(vertex >> 1u) * 2.0 - 1.0;
    let reach = mark.start.w + 1.0;
    let pixel = mix(start, finish, end) + along * (end * 2.0 - 1.0) * reach + across * side * reach;
    let clip = mix(a, b, end);
    let screen = (pixel / globals.grid.yz - 0.5) * vec2<f32>(2.0, -2.0);
    out.position = vec4<f32>(screen * clip.w, clip.z, clip.w);
    out.ends = vec4<f32>(start, finish);
    out.colour = mark.colour;
    out.kind = vec2<f32>(mark.start.w, mark.finish.w);
    return out;
}

// The mark's colour at a pixel and how much of the pixel it covers.
fn shade(in: Drawn) -> vec4<f32> {
    // How far the pixel is from the line between the ends.
    // https://iquilezles.org/articles/distfunctions2d/ (segment)
    let start = in.ends.xy;
    let line = in.ends.zw - start;
    let offset = in.position.xy - start;
    let along = clamp(dot(offset, line) / max(dot(line, line), 1e-6), 0.0, 1.0);
    let off = offset - line * along;
    let cover = clamp(in.kind.x + 0.5 - length(off), 0.0, 1.0);
    // A ball: the pixel's place on the disc gives the way the ball's
    // surface faces there, as if it were a sphere seen from far off, and
    // that is lit from the upper left. No sphere is drawn.
    let across = off / max(in.kind.x, 1e-6);
    let normal = vec3<f32>(across, sqrt(max(1.0 - dot(across, across), 0.0)));
    let light = 0.35 + 0.65 * max(dot(normal, normalize(vec3<f32>(-0.5, -0.6, 0.65))), 0.0);
    return vec4<f32>(in.colour.rgb * mix(1.0, light, in.kind.y), in.colour.a * cover);
}

@fragment
fn mark_fragment(in: Drawn) -> @location(0) vec4<f32> {
    return shade(in);
}

// How dark a ball behind a brick is drawn.
const BEHIND = 0.22;

@fragment
fn mark_fragment_behind(in: Drawn) -> @location(0) vec4<f32> {
    let lit = shade(in);
    // Lines behind a brick are not drawn at all.
    return vec4<f32>(lit.rgb * BEHIND, lit.a * in.kind.y);
}
