// Draws the ground: the level plane z = 0, to the horizon.
//
// It is not made of triangles. One triangle covers the screen, and each
// pixel works out where its line of sight meets the plane. So the ground
// has no edge to see past and costs the same however far it reaches.
// It is lit and shadowed as bricks are, and writes its depth, so bricks
// stand on it, sink into it and hide behind its horizon correctly. Seen
// from beneath it is mostly seen through, and writes no depth then (see
// `pipelines.rs`), so that marks on what stands above it still show.
//
// `common.wgsl` is put before this file: the globals, the lights and the
// shadow map; then `screen.wgsl`, the triangle over the screen.

// The ground's colour, in linear light. Far away it fades into the sky's
// (`globals.sky`), so that the horizon is soft.
const GROUND = vec3<f32>(0.20, 0.21, 0.23);
// How far away the ground has faded half way to the sky, in microbricks.
const HAZE = 6000.0;
// The lines of the grid: how dark, how wide in pixels, and how many cells
// lie between the heavier lines.
const LINE_SHADE = 0.55;
const LINE_WIDTH = 1.0;
const HEAVY_EVERY = 10.0;
// How opaque the ground is seen from beneath: mostly seen through, so
// that what stands on it shows from below.
const BENEATH = 0.35;

struct Sight {
    @builtin(position) position: vec4<f32>,
    // The pixel's place on the screen, -1 to 1 each way.
    @location(0) screen: vec2<f32>,
}

@vertex
fn ground_vertex(@builtin(vertex_index) vertex: u32) -> Sight {
    let corner = screen_corner(vertex);
    var out: Sight;
    out.position = vec4<f32>(corner, 0.5, 1.0);
    out.screen = corner;
    return out;
}

// How much of a grid's lines covers a pixel: 1 on a line, 0 between. `at`
// is the place in cells, so lines are at whole numbers.
fn lines(at: vec2<f32>) -> f32 {
    let pixel = fwidth(at);
    let off = abs(fract(at - 0.5) - 0.5) / max(pixel, vec2<f32>(1e-6));
    let on = 1.0 - smoothstep(LINE_WIDTH - 0.5, LINE_WIDTH + 0.5, min(off.x, off.y));
    // Where cells are smaller than two pixels the lines would fill the
    // ground; they fade out before that.
    let fine = max(pixel.x, pixel.y);
    return on * (1.0 - smoothstep(0.25, 0.5, fine));
}

struct Seen {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// Where the line of sight through a pixel meets the ground, and how far
// along it that is; not past 0 where it looks away from the ground.
fn sighted(screen: vec2<f32>) -> vec4<f32> {
    let far = globals.from_clip * vec4<f32>(screen, 0.5, 1.0);
    let ray = normalize(far.xyz / far.w - globals.eye.xyz);
    let along = -globals.eye.z / ray.z;
    return vec4<f32>(globals.eye.xyz + ray * along, along);
}

// The depth of a point of the world, as the picture keeps it.
fn depth_of(at: vec3<f32>) -> f32 {
    let clip = globals.view_proj * vec4<f32>(at, 1.0);
    return clip.z / clip.w;
}

@fragment
fn ground_fragment(in: Sight) -> Seen {
    // The line of sight through this pixel, and where it meets z = 0.
    let sight = sighted(in.screen);
    let along = sight.w;
    if (!(along > 0.0)) {
        // Looking away from the ground: this pixel is sky.
        discard;
    }
    let at = sight.xyz;
    let depth = depth_of(at);

    // Lit as a matt face that looks up, or down when seen from beneath,
    // where it is seen through and nothing on it is in the occlusion.
    let normal = vec3<f32>(0.0, 0.0, sign(globals.eye.z));
    let open = select(1.0, open_at(in.position.xy, depth), globals.eye.z >= 0.0);
    var lit = GROUND * matt(normal, sunlight_or_open(at, normal), open);

    let cell = globals.grid.x;
    if (cell > 0.0) {
        let fine = lines(at.xy / cell);
        let heavy = lines(at.xy / (cell * HEAVY_EVERY));
        lit *= mix(1.0, LINE_SHADE, max(fine * 0.6, heavy));
    }

    var out: Seen;
    let haze = along / (along + HAZE);
    let opaque = select(1.0, BENEATH, globals.eye.z < 0.0);
    out.colour = vec4<f32>(mix(tone_map(lit), globals.sky.rgb, haze), opaque);
    out.depth = depth;
    return out;
}

// The ground's depth and its normal, for the ambient occlusion worked out
// before the picture (see `occlusion.wgsl`), as `normal_fragment` in
// `brick.wgsl` gives a face's. Only seen from above.
struct Facing {
    @location(0) normal: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn ground_normal_fragment(in: Sight) -> Facing {
    let sight = sighted(in.screen);
    if (!(sight.w > 0.0)) {
        discard;
    }
    return Facing(vec4<f32>(0.0, 0.0, 1.0, 1.0), depth_of(sight.xyz));
}
