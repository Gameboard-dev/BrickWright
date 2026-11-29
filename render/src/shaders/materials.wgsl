// Each material's look: one function a material, and what they share.
// `brick.wgsl`'s `lit_fragment` dispatches to them by the brick's
// material; what passes and frames a material needs is decided by its row
// in `brickwright_core::brick::LOOKS`, not here. This file is joined
// between `common.wgsl` and `brick.wgsl` when the shader is built (see
// `pipelines.rs`): WGSL finds a function wherever in the module it is.

// What a face shows: its colour as the screen shows it, and how much of
// its light spreads round it as a halo, from 0 to 1 (see `post.wgsl`).
struct Shown {
    colour: vec3<f32>,
    halo: f32,
}

// What each function is given beside the face (see `brick.wgsl`'s
// `lighting`): how much of the light the line round the face leaves, 1
// away from its edges; how much of the sun reaches the point, 0 in shadow;
// and the light the selection's glow adds.
struct Lighting {
    line: f32,
    sun: f32,
    selected: f32,
}

// ---- Plastic ----
//
// Plastic, and every material that has no look of its own yet: a matt
// surface lit by the sun, the fill light and the sky.
fn plastic(in: Lit, given: Lighting) -> Shown {
    // A matt surface returns a light's strength times the cosine of its
    // angle, over pi.
    let sun = max(dot(in.normal, globals.to_sun.xyz), 0.0) * given.sun;
    let fill = max(dot(in.normal, TO_FILL), 0.0);
    var lit = in.colour.rgb * ((SUN * sun + FILL * fill) / 3.14159 + AMBIENT);
    // A little darker underneath, as under an open sky.
    lit *= mix(0.72, 1.0, in.normal.z * 0.5 + 0.5);
    return Shown(tone_map(lit * given.line + given.selected), 0.0);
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
// brick at 0 is a flat pale grey, and at 5 flat white with a halo
// (screenshots of the game, 2026-11-29).

// The light a glowing face gives at glow 0, as a share of its colour, and
// how many steps of the slider double it: 0.5 at 0, 5 at 5 and 50 at 10.
// White then shows as 206 of 255 at 0, as in the game, and as 253 at 5;
// past that only the halo grows.
const GLOWING_LEAST = 0.5;
const GLOWING_DOUBLES = 1.5;

// A glowing face. The tone curve is applied to its brightest channel and
// the colour scaled by it, so the colour keeps its hue as it brightens:
// the curve applied to each channel apart, as for lit faces, turned a
// bright blue cyan and a bright green pale, where a neon tube keeps its
// colour. Its halo grows with the slider, from none at 0.
fn glow(in: Lit, given: Lighting) -> Shown {
    let light = in.colour.rgb * GLOWING_LEAST * exp2(in.intensity / GLOWING_DOUBLES);
    let most = max(max(light.r, light.g), max(light.b, 1.0e-6));
    let shown = light * (tone_map(vec3<f32>(most)).r / most);
    return Shown(saturate(shown + given.selected), in.intensity / 10.0);
}