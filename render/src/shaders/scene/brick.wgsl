// Draws brick faces. One instance is one flat face of one brick: a triangle
// or a quadrilateral whose points are corners of the brick's box. The four
// vertices of a triangle strip pick their corner out of the instance, so
// there is no vertex buffer and no mesh per shape.
//
// The instance is four u32 (see `tiles.rs`, which packs them):
//   x: low corner of the box in its tile, in cells, 7 bits an axis; then
//      the brick's material in bits 21-28, by its place in the game's list
//      (the MATERIAL_ constants below)
//   y: size x in bits 0-15, size y in bits 16-31, in cells
//   z: size z in bits 0-15; then the face's four corner numbers, 3 bits
//      each, from bit 16
//   w: colour, red in the low byte, sRGB; in the alpha byte, the
//      material's intensity (see `intensity_of`)
//
// `common.wgsl` is put before this file: the globals, the lights and the
// shadow map; then `materials.wgsl`, each material's look (see
// `pipelines.rs`).

struct Tile {
    // the tile's cells to the world: the grid's own matrix and the tile's place in it
    model: mat4x4<f32>,
    // x: how much the tile glows white, from 0 to 1
    // y: the tile's layer, which of two surfaces in one plane is in front
    glow: vec4<f32>,
    // xyz: the tile's low corner in its set's frame, in cells
    origin: vec4<f32>,
    // The slice the set is shown with (see `scene/mod.rs`'s `Slice`): xyz,
    // where a plane across x, y and z stands, far off where there is none;
    // and the box it darkens, whose high corner's w is 1 where there is one.
    planes: vec4<f32>,
    shade_low: vec4<f32>,
    shade_high: vec4<f32>,
    // Every place a plane could be put (see `scene/mod.rs`'s `Rows`): x the
    // axis, or -1 for none; y the side's low end, z its size, w its parts.
    rows: vec4<f32>,
}

@group(1) @binding(0) var<uniform> tile: Tile;

// A cell's side in microbricks. Faces are placed in cells, the game's
// unit, and a slice is in microbricks, as the form it cuts is built.
const CELL = 0.5;

// The game's materials, by their place in its list: the numbers of
// `brickwright_core::brick`, which a test in `pipelines.rs` checks these
// against.
const MATERIAL_PLASTIC = 0u;
const MATERIAL_GLASS = 1u;
const MATERIAL_TRANSLUCENT_PLASTIC = 2u;
const MATERIAL_GLOW = 3u;
const MATERIAL_METALLIC = 4u;
const MATERIAL_HOLOGRAM = 5u;

// Whether `material` is one of `materials`, given one bit each by number,
// as `brickwright_core::brick::having` gives them: for a pass that draws
// the faces of some materials of a tile only (see `reflection.wgsl`).
fn one_of(material: u32, materials: u32) -> bool {
    return material < 32u && ((materials >> material) & 1u) == 1u;
}

// Where a pass puts the corners of a face it leaves out: all four behind
// the eye at one point, so that the face covers no pixel.
const LEFT_OUT = vec4<f32>(0.0, 0.0, -1.0, 1.0);

// A material's intensity, from 0 to 10 as its slider in the panel has it,
// from the colour's alpha byte, where the editor keeps it: 255 is 0 and 0
// is 10, in tenths of the way, rounded, as `brickwright_core::brick::intensity`
// reads it. For Glass and Translucent Plastic it is the transparency, for Glow the
// glow, for Metallic the reflectivity and for Hologram the opaqueness.
// Plastic has none; its alpha is whatever a material it had before left.
fn intensity_of(alpha: u32) -> f32 {
    return f32(((255u - alpha) * 10u + 127u) / 255u);
}

fn corner(face: vec4<u32>, vertex: u32) -> vec3<f32> {
    let which = (face.z >> (16u + 3u * vertex)) & 7u;
    let low = vec3<f32>((vec3<u32>(face.x) >> vec3<u32>(0u, 7u, 14u)) & vec3<u32>(127u));
    let size = vec3<f32>(vec3<u32>(face.y & 0xffffu, face.y >> 16u, face.z & 0xffffu));
    let unit = vec3<f32>((vec3<u32>(which) >> vec3<u32>(0u, 1u, 2u)) & vec3<u32>(1u));
    return low + size * unit;
}

fn world(face: vec4<u32>, vertex: u32) -> vec3<f32> {
    return (tile.model * vec4<f32>(corner(face, vertex), 1.0)).xyz;
}

struct Lit {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    // How far the point is from each edge of its face: 0 on the edge, 1 at
    // the far side. A triangle uses three; its fourth stays 1.
    @location(3) rim: vec4<f32>,
    // How much the face glows white: its tile's glow, carried here because
    // the tile is known to this stage alone.
    @location(4) @interpolate(flat) glow: f32,
    // The point in its set's frame, for a slice.
    @location(5) local: vec3<f32>,
    // The brick's material, one of the MATERIAL_ constants, and its
    // intensity from 0 to 10 (see `intensity_of`).
    @location(6) @interpolate(flat) material: u32,
    @location(7) @interpolate(flat) intensity: f32,
}

// The direction from a point of a face to the eye.
fn towards_eye(in: Lit) -> vec3<f32> {
    return normalize(globals.eye.xyz - in.world);
}

@vertex
fn lit_vertex(@builtin(vertex_index) vertex: u32, @location(0) face: vec4<u32>) -> Lit {
    return lit(vertex, face);
}

// A corner of a face as the lit pass draws it, which the passes that draw
// the same faces again share: an entry point can't be called.
fn lit(vertex: u32, face: vec4<u32>) -> Lit {
    var out: Lit;
    out.glow = tile.glow.x;
    out.local = (corner(face, vertex) + tile.origin.xyz) * CELL;
    out.world = world(face, vertex);
    out.clip = globals.view_proj * vec4<f32>(out.world, 1.0);
    // Two surfaces in one plane come out at depths a last digit apart,
    // differently at each pixel, and flicker. A layer brings its tile
    // nearer by a part in thirty thousand of its distance for each layer:
    // far more than that last digit, and far too little to be seen. Depth
    // is the near plane's distance over the point's, so it is scaled.
    out.clip.z *= 1.0 + tile.glow.y * LAYER;
    // The strip's first three corners run anticlockwise seen from outside,
    // so their cross product looks outward. Worked out here and not from
    // screen derivatives, which flip with the target's handedness.
    let a = world(face, 0u);
    out.normal = normalize(cross(world(face, 1u) - a, world(face, 2u) - a));
    let bytes = (vec4<u32>(face.w) >> vec4<u32>(0u, 8u, 16u, 24u)) & vec4<u32>(255u);
    let rgba = vec4<f32>(bytes) / 255.0;
    out.colour = vec4<f32>(from_srgb(rgba.rgb), rgba.a);
    out.material = (face.x >> 21u) & 255u;
    out.intensity = intensity_of(bytes.w);
    // A triangle repeats its third corner as the strip's fourth.
    let triangle = ((face.z >> 22u) & 7u) == ((face.z >> 25u) & 7u);
    let across = f32(vertex & 1u);
    let along = f32(vertex >> 1u);
    if triangle {
        out.rim = vec4<f32>(f32(vertex == 0u), f32(vertex == 1u), f32(vertex >= 2u), 1.0);
    } else {
        out.rim = vec4<f32>(across, along, 1.0 - across, 1.0 - along);
    }
    return out;
}

// The dark line round every face, which shows where one brick ends and the
// next begins: how dark, and how wide in pixels.
const LINE_SHADE = 0.28;
const LINE_WIDTH = 1.3;
// How much nearer one layer brings a tile, as a share of its distance.
const LAYER = 0.00003;
// The glow: white light added to a face, this much where it is seen
// square on and this much more where it is seen edge on, so that the form
// is rimmed with light and keeps its own colours.
const GLOW = 0.18;
const GLOW_RIM = 1.2;
// A slice's line round the surface: how wide in pixels, and its colour
// across each axis, as the axes are coloured. What a cut would take is
// darkened to this share of its light.
const SLICE_WIDTH = 1.6;
const SLICE_X = vec3<f32>(0.85, 0.06, 0.04);
const SLICE_Y = vec3<f32>(0.08, 0.62, 0.06);
const SLICE_Z = vec3<f32>(0.05, 0.16, 0.95);
const SLICE_SHADE = 0.35;
// The rows of places a plane could be put: a black line this many pixels
// wide, edged each side by a pale band this much wider. A brick's edge is
// a grey line with no pale edge, so the two are told apart at a glance.
const ROW_WIDTH = 1.2;
const ROW_EDGE = 1.0;
const ROW_PALE = vec3<f32>(0.92, 0.92, 0.88);

// How far a point along the rows' axis is from the nearest row, in
// pixels: the rows are at the side's low end and each whole share of it
// between its ends, rounded half up as `slice.rs` rounds them. Only the
// shares either side of the point are looked at.
fn from_rows(along: f32, pixel: f32) -> f32 {
    let low = tile.rows.y;
    let size = tile.rows.z;
    let parts = tile.rows.w;
    let near = round((along - low) / size * parts);
    var off = 1.0e9;
    for (var k = -1.0; k <= 1.0; k += 1.0) {
        let share = near + k;
        if share >= 1.0 && share <= parts - 1.0 {
            off = min(off, abs(along - (low + floor(size * share / parts + 0.5))));
        }
    }
    return off / pixel;
}

// The light of a point with its slice drawn on it: darkened where it is
// in the slice's box, and coloured where a plane crosses it. A face that
// lies in a plane does not change along its axis, and is not a line: the
// faces across it show where it is.
fn sliced(lit: vec3<f32>, local: vec3<f32>) -> vec3<f32> {
    // A tile not being cut, as nearly every tile is, has no box, no rows
    // and its planes far off (`NO_PLANE` in `scene/mod.rs`), which change
    // no pixel: it leaves at once. The test is on the tile's uniform, the
    // same for every pixel of a draw, so the measures across pixels below
    // are still taken together. It made a frame of a landscape of 200,000
    // bricks on Windows' software renderer 2 to 4 ms shorter (56 ms).
    if tile.shade_high.w < 0.5 && tile.rows.x < 0.0 && all(tile.planes.xyz > vec3<f32>(1.0e8)) {
        return lit;
    }
    var out = lit;
    let inside = all(local >= tile.shade_low.xyz) && all(local <= tile.shade_high.xyz);
    if tile.shade_high.w > 0.5 && inside {
        out *= SLICE_SHADE;
    }
    let pixel = fwidth(local);
    let axis = i32(tile.rows.x);
    if axis >= 0 && pixel[axis] > 1.0e-5 {
        let off = from_rows(local[axis], pixel[axis]);
        let pale = 1.0 - smoothstep(ROW_WIDTH + ROW_EDGE - 0.5, ROW_WIDTH + ROW_EDGE + 0.5, off);
        let dark = 1.0 - smoothstep(ROW_WIDTH - 0.5, ROW_WIDTH + 0.5, off);
        out = mix(out, ROW_PALE, pale);
        out = mix(out, vec3<f32>(0.0), dark);
    }
    let off = abs(local - tile.planes.xyz);
    let on = select(vec3<f32>(0.0), 1.0 - smoothstep(pixel * (SLICE_WIDTH - 0.5), pixel * (SLICE_WIDTH + 0.5), off), pixel > vec3<f32>(1.0e-5));
    out = mix(out, SLICE_X, on.x);
    out = mix(out, SLICE_Y, on.y);
    out = mix(out, SLICE_Z, on.z);
    return out;
}

// How much of a point is the dark line round its face, from 0 away from
// the face's edges to 1 on them.
fn line_of(rim: vec4<f32>) -> f32 {
    // The line: dark within LINE_WIDTH pixels of the nearest edge.
    let pixel = fwidth(rim);
    let inside = smoothstep(pixel * (LINE_WIDTH - 0.5), pixel * (LINE_WIDTH + 0.5), rim);
    let line = 1.0 - min(min(inside.x, inside.y), min(inside.z, inside.w));
    // A face only a few pixels across would be all line, and a distant
    // lawn would turn dark. The line fades out as the face shrinks: gone
    // when the face is under about three pixels across.
    let small = smoothstep(0.1, 0.35, max(max(pixel.x, pixel.y), max(pixel.z, pixel.w)));
    return line * (1.0 - small);
}

// What every material's function is given (see `materials.wgsl`), worked
// out before the materials part ways. The line is measured across pixels
// and the shadow map is read, which every pixel must do together; read
// inside the materials' branches, they made a frame on Windows' software
// renderer three times as long, though every pixel took the same branch.
// The shadow map is read once a pixel: a second read for glass's
// highlight cost that renderer 30 ms a frame. `open` is how much of the
// light from round the build reaches the point (see `open_at`).
fn lighting(in: Lit, open: f32) -> Lighting {
    // The light the selection's glow adds (see `Renderer::set_glow`).
    let edge_on = 1.0 - abs(dot(in.normal, towards_eye(in)));
    let selected = in.glow * (GLOW + GLOW_RIM * edge_on * edge_on);
    let rise = fwidth(in.world.z);
    return Lighting(line_of(in.rim), sunlight(in.world, in.normal), open, selected, rise);
}

@fragment
fn lit_fragment(in: Lit) -> @location(0) vec4<f32> {
    let given = lighting(in, open_at(in.clip.xy, in.clip.z));
    var shown: Shown;
    switch in.material {
        case MATERIAL_GLOW: {
            shown = glow(in, given);
        }
        // Metal is drawn as plastic here, and over every pixel of it by the
        // reflections' pass after this one (see `reflection.wgsl`). The bricks'
        // pass would draw it only for a reflection of it in other metal to
        // show; and a case for it here, though no pixel of a frame without
        // metal took it, made every frame of Windows' software renderer a
        // third longer, a cheap stand-in a tenth. Glass and Translucent
        // Plastic at transparency 0 are solid, and drawn as plastic.
        default: {
            shown = plastic(in, given);
        }
    }
    // A solid face hides what is behind it, so the picture's alpha is 1.
    // The colour's alpha is the material's intensity, and written here it
    // left a glowing brick half see-through in a screenshot.
    return vec4<f32>(sliced(shown.colour, in.local), 1.0);
}

// What a face seen through adds to the two pictures of `transparency.rs`: its
// colour times its opacity and its weight, with its opacity as the alpha that
// the sum multiplies what shows behind by; and its opacity times its weight.
struct Layer {
    @location(0) sum: vec4<f32>,
    @location(1) weight: f32,
}

// How strongly a face seen through, `distance` from the eye, counts where
// several cover one pixel: the nearer, the more. It cancels where one face
// covers a pixel. Over several, the right weight of each face would be one
// over how much of it the faces in front let through, which only their order
// could tell; the nearer a face, the fewer are in front of it.
//
// The weight falls as the cube of the distance over the distance to the
// nearest tile seen through in view (`globals.look.y`): a face twice as far
// counts an eighth as much. Measured from that tile, the weight is the same
// whatever the size of the scene: only the ratio of distances counts, as the
// paper's weights do only within the range they were made for. It is held
// between 1 and 1000, so that the sum stays within what a half float holds
// with its full precision: faces beyond about eight times that distance count
// alike. The cube was measured against drawing from the back forwards where
// that is exact (a glass sphere, four panes in tiles of their own): the
// square and the eighth power both differed from it more on the sphere, and
// the eighth power less on the panes.
// https://jcgt.org/published/0002/02/09/ (equations 6 to 10)
fn weight(opaque: f32, distance: f32) -> f32 {
    let nearer = globals.look.y / max(distance, 1.0e-3);
    return opaque * clamp(500.0 * nearer * nearer * nearer, 1.0, 1000.0);
}

// A face seen through, drawn after everything solid into the sum and the
// weights, in any order: the one way into the picture for every material
// seen through (see `transparency.rs`). Each material's function gives its colour
// and how opaque it is (see `materials.wgsl`).
@fragment
fn see_through_fragment(in: Lit) -> Layer {
    // Seen from inside its brick, the face is lit as the side turned to the
    // eye: the inside of the far wall of a glass box.
    var face = in;
    face.normal = select(-in.normal, in.normal, dot(in.normal, towards_eye(in)) >= 0.0);
    // The occlusion is of the solid surface behind, not of this face.
    let given = lighting(face, 1.0);
    var shown: Shown;
    switch in.material {
        case MATERIAL_GLASS: {
            shown = glass(face, given);
        }
        case MATERIAL_HOLOGRAM: {
            shown = hologram(face, given);
        }
        default: {
            shown = translucent_plastic(face, given);
        }
    }
    let w = weight(shown.opaque, distance(in.world, globals.eye.xyz));
    return Layer(vec4<f32>(sliced(shown.colour, in.local) * shown.opaque * w, shown.opaque), shown.opaque * w);
}
// The faces' normals, for the ambient occlusion worked out before the
// picture (see `occlusion.wgsl`).
@fragment
fn normal_fragment(in: Lit) -> @location(0) vec4<f32> {
    return vec4<f32>(in.normal, 1.0);
}

// The shadow map: the same faces seen from the sun, depth only.
@vertex
fn shadow_vertex(@builtin(vertex_index) vertex: u32, @location(0) face: vec4<u32>) -> @builtin(position) vec4<f32> {
    return globals.sun_proj * vec4<f32>(world(face, vertex), 1.0);
}
