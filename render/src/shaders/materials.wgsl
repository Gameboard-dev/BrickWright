// Each material's look: one function a material, and what they share.
// `brick.wgsl` dispatches to them by the brick's material: `lit_fragment`
// for solid faces, `see_through_fragment` for faces seen through, and
// `ssr.wgsl`'s `metal_fragment` for metal. Which bricks are seen
// through, and what passes and frames a material needs, is decided by its
// row in `brickwright_core::brick::LOOKS`, not here. This file is joined
// between `common.wgsl` and `brick.wgsl` when the shader is built (see
// `pipelines.rs`): WGSL finds a function wherever in the module it is.

// What a face shows: its colour as the screen shows it, and how opaque it
// is: 1 for a solid face, less for one seen through, which is blended over
// what is behind it by that much.
struct Shown {
    colour: vec3<f32>,
    opaque: f32,
}

// What each function is given beside the face (see `brick.wgsl`'s
// `lighting`): how much of the point is the dark line round the face, 0
// away from its edges and 1 on them; how much of the sun reaches the
// point, 0 in shadow; the light the selection's glow adds; and how much
// height in the world one pixel spans there, to draw level bands
// smoothed.
struct Lighting {
    line: f32,
    sun: f32,
    selected: f32,
    rise: f32,
}

// ---- Plastic ----
//
// Plastic, and every material that has no look of its own yet: Unreal
// Engine's default lit model, as the game's plastic is drawn ("Physically
// Based Materials",
// https://dev.epicgames.com/documentation/en-us/unreal-engine/physically-based-materials-in-unreal-engine).
// A dielectric: its colour scatters the light that enters it, and its
// surface reflects a little of what falls on it, about 4% seen square on
// and more seen edge on (`fresnel`). What is reflected is not coloured,
// so a red brick keeps its red and gains a pale sheen: the sun's
// highlight (`specular`) and a soft reflection of the sky.

// How much a dielectric reflects seen square on. Unreal's Specular input
// is 0.5 unless set, and it takes 0.08 times that, 0.04: the share for a
// refractive index of 1.5, as most plastics and glass have.
const DIELECTRIC_F0 = 0.04;
// Plastic's roughness: 0.5, Unreal's own for a material that sets none.
// Its highlight is broad and soft, a sheen over a quarter of a sphere
// facing the sun, where a smoother surface gives a small bright spot
// that reads as wet or varnished, and a rougher one hardly any.
const PLASTIC_ROUGHNESS = 0.5;

// The light a dielectric face sends the eye, in three parts, each as
// light before the tone curve: what its colour scatters, what its surface
// reflects of what is round it (`surroundings`, of which it reflects the
// share `reflects`), and the sun's highlight. The scattered part keeps
// only the light the surface does not reflect, so the face's own colour
// is not washed out by its sheen. Plastic, Glass and Translucent Plastic
// take what they need of these.
struct Dielectric {
    scattered: vec3<f32>,
    surroundings: vec3<f32>,
    reflects: f32,
    highlight: vec3<f32>,
}

fn dielectric(in: Lit, given: Lighting, roughness: f32) -> Dielectric {
    let to_eye = towards_eye(in);
    let cosine = max(dot(in.normal, to_eye), 1.0e-4);
    let f0 = vec3<f32>(DIELECTRIC_F0);
    // Averaged over the directions the roughness spreads the reflection
    // into, as Unreal does: a rough face seen edge on reflects less than
    // Schlick's curve for a smooth one says.
    let reflects = reflectance(f0, roughness, cosine).x;

    // What is round it, taken as grey: as bright as the sky and ground it
    // reflects, without their blue. The analytic sky is a deep blue so that
    // a mirror shows which way it faces (`environment`); reflected in its
    // own colour, it turned the sunlit top of a red brick pink, its blue
    // rising from 46 to 75 of 255 where its red stayed.
    let round = vec3<f32>(luminance(surroundings(in, roughness, environment(mirrored(in)))));
    let highlight = specular(in.normal, to_eye, roughness, f0) * given.sun;
    return Dielectric(scattered(in, given) * (1.0 - reflects), round, reflects, highlight);
}

// What a face's colour scatters of the light that falls on it.
fn scattered(in: Lit, given: Lighting) -> vec3<f32> {
    // A little darker underneath, as under an open sky.
    return in.colour.rgb * matt(in.normal, given.sun) * mix(0.72, 1.0, in.normal.z * 0.5 + 0.5);
}

fn plastic(in: Lit, given: Lighting) -> Shown {
    var lit: vec3<f32>;
    if sheen {
        let d = dielectric(in, given, PLASTIC_ROUGHNESS);
        lit = d.scattered + d.surroundings * d.reflects + d.highlight;
    } else {
        lit = scattered(in, given);
    }
    lit *= mix(1.0, LINE_SHADE, given.line);
    return Shown(tone_map(lit + given.selected), 1.0);
}

// ---- Glow ----
//
// A brick that gives light of its own, as a neon tube does. Its face
// shows its own colour at its own brightness, whatever light falls on it:
// the sun, the sky and shadows leave it as it is, and so does the dark
// line round each face, which a brick lit from outside shows where its
// faces meet. A glowing form reads as one bright shape. Its light does not
// reach the bricks round it.
//
// The slider is how brightly it glows, from 0 to 10. The game draws a
// glowing brick unlit and without edges at every setting, 0 too: a white
// brick at 0 is a flat pale grey, and at 5 flat white (screenshots of the
// game, 2026-11-29). The game also spreads a halo round it and lights the
// bricks near it; the editor's view leaves both out (docs/scope.md).

// The light a glowing face gives at glow 0, as a share of its colour, and
// how many steps of the slider double it: 0.5 at 0, 5 at 5 and 50 at 10.
// White then shows as 206 of 255 at 0, as in the game, and as 253 at 5;
// past that a bright colour still brightens, and white stays white.
const GLOWING_LEAST = 0.5;
const GLOWING_DOUBLES = 1.5;

// A glowing face. The tone curve is applied to its brightest channel and
// the colour scaled by it, so the colour keeps its hue as it brightens:
// the curve applied to each channel apart, as for lit faces, turned a
// bright blue cyan and a bright green pale, where a neon tube keeps its
// colour.
fn glow(in: Lit, given: Lighting) -> Shown {
    let light = in.colour.rgb * GLOWING_LEAST * exp2(in.intensity / GLOWING_DOUBLES);
    let most = max(max(light.r, light.g), max(light.b, 1.0e-6));
    let shown = light * (tone_map(vec3<f32>(most)).r / most);
    return Shown(saturate(shown + given.selected), 1.0);
}

// ---- Shared ----

// How much light a smooth surface reflects at `cosine`, the cosine of the
// angle between the eye and its normal (or the half way direction): its
// reflectance seen square on, `f0`, rising to all of it seen edge on.
// Christophe Schlick, "An Inexpensive BRDF Model for Physically-based
// Rendering", Computer Graphics Forum 13(3), 1994:
// https://doi.org/10.1111/1467-8659.1330233
fn fresnel(f0: vec3<f32>, cosine: f32) -> vec3<f32> {
    return f0 + (1.0 - f0) * pow(1.0 - saturate(cosine), 5.0);
}

// The sun's highlight on a surface of `roughness`, from 0 (a mirror) to 1,
// and reflectance `f0`, seen from `to_eye`: light as the sun gives it, not
// yet shadowed. The microfacet model Unreal Engine lights with: the GGX
// distribution of facets, Schlick's approximation of Smith's shadowing
// between them with k = (roughness + 1)² / 8 for a light, and `fresnel`.
// Brian Karis, "Real Shading in Unreal Engine 4", SIGGRAPH 2013:
// https://blog.selfshadow.com/publications/s2013-shading-course/karis/s2013_pbs_epic_notes_v2.pdf
fn specular(normal: vec3<f32>, to_eye: vec3<f32>, roughness: f32, f0: vec3<f32>) -> vec3<f32> {
    let to_sun = globals.to_sun.xyz;
    let half_way = normalize(to_sun + to_eye);
    let nl = max(dot(normal, to_sun), 0.0);
    let nv = max(dot(normal, to_eye), 1.0e-4);
    let nh = max(dot(normal, half_way), 0.0);
    let a = roughness * roughness;
    let a2 = a * a;
    let facets = a2 / (PI * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    // The model divides by 4 (n.l)(n.v) and takes n.l of the light; each
    // of Smith's two terms has its cosine above, so they cancel to this.
    let shadowing = nl / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k) * 4.0);
    return SUN * facets * shadowing * fresnel(f0, dot(to_eye, half_way));
}

// The world round the build as light, seen along `direction`, where the
// picture has nothing to show: what a mirror shows of what is off the
// screen. Worked out, not read from a texture: a sky pale at the horizon
// and deep blue overhead, and below the horizon ground that darkens
// downwards. The view's own sky is one colour, but a mirror of one colour
// showed every face turned up alike, a clear glass ball where the game's
// metal sphere shows each face a different brightness.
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

// ---- Seen through: Glass and Translucent Plastic ----
//
// Each is drawn over what is behind it, blended by how opaque it is (see
// `brick.wgsl`'s `see_through_fragment`). The slider is Transparency: at 0
// the brick is solid and drawn as plastic, never here.

// How opaque Translucent Plastic is at transparency 10, its clearest: still
// faintly seen, as in the game, where the clearest pane still shows.
const CLEAREST = 0.12;
// "Glass is slightly more transparent than translucent plastic at the same
// transparency" (the user, of the game). So Glass lets through this many
// times the light Translucent Plastic does at the same setting. What is let
// through is 0 at transparency 0, so both are opaque there, and Glass at 10
// is this much clearer than CLEAREST: opacity 0.03.
const GLASS_CLEARER = 1.1;
// The line round each face is this much more opaque than the rest of it, so
// the panes of a clear form can be told apart.
const LINE_OPACITY = 0.5;

// How much light a face seen through lets past, from 0 to 1, by its
// intensity, which is its transparency, for a material that lets through
// `clearer` times what Translucent Plastic does.
fn let_through(in: Lit, clearer: f32) -> f32 {
    return in.intensity / 10.0 * (1.0 - CLEAREST) * clearer;
}

// Glass: clear and glossy, a dielectric as plastic is (`dielectric`), but
// smoother. It reflects about 4% seen square on, and more towards the
// edge of a form, where it is seen edge on, so that the edge is darker
// and less clear. Seen square on, its opacity is what its transparency
// says, as the user matched it to the game's, so only what it reflects
// beyond that share is added: the sky and ground round it, as plastic
// reflects them. It shows the sun's highlight sharply.
//
// Smooth enough for a small sharp highlight, as the game's glass sphere
// shows. Glass's highlight was first Blinn-Phong's of exponent 120; GGX of
// roughness r is about as wide as Blinn-Phong of exponent 2 / r⁴ - 2
// (Walter et al., "Microfacet Models for Refraction through Rough
// Surfaces", EGSR 2007, https://doi.org/10.2312/EGWR/EGSR07/195-206), so
// 0.4 is about exponent 76, whose longer tail made its white middle about
// as large as before: as many white pixels within a factor of two from
// four views of the white glass sphere.
const GLASS_ROUGHNESS = 0.4;
// How strong the highlight is: white over its middle, where the sun's
// light it reflects, as `specular` gives it, is above 1 / GLASS_HIGHLIGHT,
// and fading out round it.
const GLASS_HIGHLIGHT = 3.6;

fn glass(in: Lit, given: Lighting) -> Shown {
    let d = dielectric(in, given, GLASS_ROUGHNESS);
    let lit = tone_map(d.scattered * mix(1.0, LINE_SHADE, given.line) + given.selected);
    let opacity = 1.0 - let_through(in, GLASS_CLEARER);
    // Smooth, so Schlick's curve as it is: the share reflected beyond
    // what is reflected seen square on.
    let reflects = fresnel(vec3<f32>(DIELECTRIC_F0), dot(in.normal, towards_eye(in))).x - DIELECTRIC_F0;
    // Laid over by its opacity, then what is still let through laid over
    // by the share reflected.
    let covers = opacity + (1.0 - opacity) * reflects;
    let colour = (lit * opacity + tone_map(d.surroundings) * (covers - opacity)) / max(covers, 1.0e-4);
    let line = mix(covers, 1.0, given.line * LINE_OPACITY);
    // The sun's light is near white, so its mean says how bright.
    let highlight = saturate(dot(d.highlight, vec3<f32>(1.0 / 3.0)) * GLASS_HIGHLIGHT);
    return Shown(mix(colour, vec3<f32>(1.0), highlight), mix(line, 1.0, highlight));
}

// Translucent Plastic: milky. Light is scattered inside it, so it lightens
// what is behind it with a pale haze, its own colour lit softly from all
// round, with plastic's soft sheen under it and not glass's sharp highlight.
// `MILK` is how much of its colour is the
// haze and how much the lit face. The haze is the face's only: the line
// round each face stays the dark line every brick has, as opaque as glass's
// (the user: "Translucent Plastic is just less sheeny. Edges of bricks
// remain black lines").
const MILK = 0.45;

fn translucent_plastic(in: Lit, given: Lighting) -> Shown {
    let lit = plastic(in, given).colour;
    let haze = tone_map(mix(in.colour.rgb, vec3<f32>(1.0), 0.25) * (AMBIENT + 0.55));
    let colour = mix(mix(lit, haze, MILK), lit, given.line);
    let line = mix(1.0 - let_through(in, 1.0), 1.0, given.line * LINE_OPACITY);
    return Shown(colour, line);
}

// ---- Metallic ----
//
// Unreal Engine's metal: a material whose metallic input is 1 has no
// colour of its own beneath its reflection; its base colour tints what
// it reflects ("Physically Based Materials",
// https://dev.epicgames.com/documentation/en-us/unreal-engine/physically-based-materials-in-unreal-engine).
// So a metal face is what it mirrors, tinted by its colour, and the sun's
// highlight on it. The game adds screen-space reflections, as the editor
// does (see `ssr.wgsl`): `mirrored_light` is the light the face mirrors,
// from that pass, or in the bricks' own pass the `environment`.
//
// The slider is Reflectivity, and the game's runs the other way from its
// name: 0 is a mirror and 10 does not reflect at all. It is taken as
// Unreal's roughness, from 0 to 1: at 10 the metal mirrors no picture,
// only the blurred light of the sky and the ground round it, as rough
// metal does, and the sun's highlight spreads wide and dim.

// The reflectance of silver seen square on, from Unreal's table of
// measured metals in the page above: the most of each colour that a metal
// reflects. A white metal brick is silver, a little warm, where a
// reflectance of 1 made it a perfect mirror the colour of the sky.
const SILVER = vec3<f32>(0.972, 0.960, 0.915);
// The roughest the sun's highlight is drawn with: a perfect mirror would
// show the sun as a point no pixel holds.
const METAL_SUN_SPREAD = 0.08;
// The thin bright line the game draws round a metal brick's faces, where
// a bevelled edge catches the light: how much of the light round it, along
// the face's normal, the innermost part of the line round the face adds.
// Mixed towards one bright colour, as at first, it drew a white wire
// round every face; added in proportion, it stays faint on dark faces.
const METAL_EDGE = 0.6;
// The light round a face's half of the world, for a rough face: the
// sky's and the ground's light, averaged.
const SKY_ROUND = vec3<f32>(0.25, 0.38, 0.72);
const GROUND_ROUND = vec3<f32>(0.11, 0.12, 0.15);

// How much of what is round it a metal of reflectance `f0` and `roughness`
// reflects towards an eye at `cosine` to its normal, averaged over the
// directions its roughness spreads it into: the second half of Unreal's
// split sum (Karis 2013, above), in the fit Karis made for phones,
// "Physically Based Shading on Mobile", 2014:
// https://www.unrealengine.com/en-US/blog/physically-based-shading-on-mobile
fn reflectance(f0: vec3<f32>, roughness: f32, cosine: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * cosine)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

// The direction a face mirrors the eye into.
fn mirrored(in: Lit) -> vec3<f32> {
    return reflect(-towards_eye(in), in.normal);
}

// The first half of Unreal's split sum (Karis 2013, above): the light
// round a face of `roughness` that it reflects, blurred by its roughness.
// `mirrored_light` is what it would mirror if it were smooth. A rough
// face's mirror direction leans towards its normal, and its light towards
// the average of the half of the world it faces. Metal and the
// dielectrics share it.
fn surroundings(in: Lit, roughness: f32, mirrored_light: vec3<f32>) -> vec3<f32> {
    let leaning = normalize(mix(mirrored(in), in.normal, roughness * roughness));
    let round = mix(GROUND_ROUND, SKY_ROUND, in.normal.z * 0.5 + 0.5);
    let sharp = mix(mirrored_light, environment(leaning), roughness);
    return mix(sharp, round, roughness * roughness);
}

fn metal(in: Lit, given: Lighting, mirrored_light: vec3<f32>) -> Shown {
    let roughness = in.intensity / 10.0;
    let to_eye = towards_eye(in);
    let f0 = in.colour.rgb * SILVER;
    let cosine = max(dot(in.normal, to_eye), 1.0e-4);
    let seen = surroundings(in, roughness, mirrored_light);
    var light = reflectance(f0, roughness, cosine) * seen;
    light += specular(in.normal, to_eye, max(roughness, METAL_SUN_SPREAD), f0) * given.sun;
    // The game shows a metal brick's edges as thin bright lines, where a
    // plastic brick's are dark: the innermost part of the line here is
    // light.
    let edge = pow(given.line, 6.0);
    light += environment(in.normal) * f0 * edge * METAL_EDGE;
    return Shown(tone_map(light + given.selected), 1.0);
}

// ---- Hologram ----
//
// Light in the shape of the form, seen through: the game draws a hologram
// whitish and see-through, its far side showing through its near side,
// with level bands of light of different widths moving up and down it
// (screenshots of the game, 2026-11-29). The bands are level in the
// world, so they run round the form unbroken from face to face and brick
// to brick, as rings round a sphere, whichever way the form is turned.
// The brick edges show faintly.
//
// The slider is Opaqueness: 0 is the faintest and 10 the most opaque.
//
// The bands are made of three sets of stripes. Each row is one set: how
// far apart its stripes are in microbricks, how many times they pass a
// point in the minute the moving looks repeat in (`Renderer::time`; up
// where positive, down where negative), and the share of the distance
// between them each one is wide. Each moves a whole number of times in
// that minute, so the minute wraps with no jump. Three sets of different
// spacing and speed cross into bands of every width.
const STRIPE_SETS = array<vec3<f32>, 3>(
    vec3<f32>(7.0, 40.0, 0.30),
    vec3<f32>(3.1, -50.0, 0.22),
    vec3<f32>(1.9, 60.0, 0.14),
);
// How bright each set's stripes are beside the widest's.
const STRIPE_LIGHT = vec3<f32>(1.0, 0.7, 0.45);
// How opaque a hologram is at 0 and at 10, between its bands and on them.
const HOLOGRAM_FAINTEST = vec2<f32>(0.02, 0.10);
const HOLOGRAM_MOST = vec2<f32>(0.30, 0.80);
// How far towards white its colour is taken: the game's look whitish.
const HOLOGRAM_WHITE = 0.45;

// How much of a band covers a point at `height`, from 0 to 1, with its
// edges smoothed over the `rise` one pixel spans there. Worked out, not
// read from a texture.
fn bands(height: f32, rise: f32) -> f32 {
    var on = 0.0;
    for (var i = 0; i < 3; i++) {
        let stripes = STRIPE_SETS[i];
        let phase = height / stripes.x - globals.look.x * stripes.y;
        // How far the point is from the middle of its stripe, as a share of
        // the distance between stripes.
        let off = abs(fract(phase + 0.5) - 0.5);
        let half = stripes.z * 0.5;
        let soft = rise / stripes.x;
        on = max(on, (1.0 - smoothstep(half - soft, half + soft, off)) * STRIPE_LIGHT[i]);
    }
    return on;
}

fn hologram(in: Lit, given: Lighting) -> Shown {
    let opaqueness = in.intensity / 10.0;
    let band = bands(in.world.z, given.rise);
    let to_eye = towards_eye(in);
    // Brighter where the face is seen edge on, as light in a sheet is.
    let edge_on = 1.0 - abs(dot(in.normal, to_eye));
    let tint = mix(in.colour.rgb, vec3<f32>(1.0), HOLOGRAM_WHITE);
    let light = tint * (0.35 + 0.65 * band + 0.3 * edge_on * edge_on) + 0.12 * given.line;
    let faint = mix(HOLOGRAM_FAINTEST, HOLOGRAM_MOST, opaqueness);
    let opaque = mix(faint.x, faint.y, band) + 0.1 * given.line;
    return Shown(saturate(light + given.selected), saturate(opaque));
}