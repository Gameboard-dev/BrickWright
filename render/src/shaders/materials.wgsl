// How each material looks that is not plain lit plastic: one function per
// material, and the pieces they share. This file is put after `brick.wgsl`
// when the bricks' shader is made (see `pipelines.rs`), so it reads that
// file's `Lit`, `shade` and constants, and `common.wgsl`'s lights. Each look
// is given the face as `shade` lit it, with its line in w, and gives the
// colour and in w how opaque it is.

// How much of the light that meets a surface it reflects, by Schlick's
// approximation of the Fresnel equations: `f0` seen square on, rising to
// all of it seen edge on. `cos_theta` is the cosine of the angle between
// the surface's normal and the direction to the eye.
// Schlick, "An Inexpensive BRDF Model for Physically-based Rendering",
// Computer Graphics Forum 13(3), 1994: https://doi.org/10.1111/1467-8659.1330233
fn fresnel(cos_theta: f32, f0: f32) -> f32 {
    return f0 + (1.0 - f0) * pow(1.0 - saturate(cos_theta), 5.0);
}

// The sun's highlight on a glossy surface with `normal`, seen along
// `to_eye`, by the Blinn-Phong model: brightest where the normal is halfway
// between the eye and the sun, narrower the higher `shininess` is. The
// factor (shininess + 8) / (8 pi) keeps the light it reflects in all the
// same at any shininess. The caller multiplies in the sun's shadow, which
// it has from lighting the face (see `shade_in`).
// https://en.wikipedia.org/wiki/Blinn%E2%80%93Phong_reflection_model
fn specular(normal: vec3<f32>, to_eye: vec3<f32>, shininess: f32) -> f32 {
    let halfway = normalize(to_eye + globals.to_sun.xyz);
    let lit = select(0.0, 1.0, dot(normal, globals.to_sun.xyz) > 0.0);
    return lit * (shininess + 8.0) / 25.13 * pow(max(dot(normal, halfway), 0.0), shininess);
}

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
// material's intensity, which is its transparency.
fn let_through(in: Lit) -> f32 {
    let clearer = select(1.0, GLASS_CLEARER, in.material == MATERIAL_GLASS);
    return in.intensity / 10.0 * (1.0 - CLEAREST) * clearer;
}

// Glass: clear and glossy. It reflects as glass does, about 4% seen square
// on, the share for a refractive index of 1.5, and more towards the edge
// of a form, where it is seen edge on, so that the edge is darker and less
// clear. Seen square on, its opacity is what its transparency says, as the
// user matched it to the game's, so only what it reflects beyond that
// share is added. What it reflects is taken as a dim sky, the face's
// colour in the light from everywhere. It shows the sun's highlight
// sharply.
const GLASS_F0 = 0.04;
const GLASS_SHININESS = 120.0;
// How strong the highlight is: white over its middle, where the specular
// term is above 1 / GLASS_HIGHLIGHT, and fading out round it.
const GLASS_HIGHLIGHT = 0.25;

fn glass(in: Lit, shaded: vec4<f32>, sunlit: f32, normal: vec3<f32>, to_eye: vec3<f32>) -> vec4<f32> {
    let opacity = 1.0 - let_through(in);
    let reflects = fresnel(dot(normal, to_eye), GLASS_F0) - GLASS_F0;
    // Laid over by its opacity, then what is still let through laid over
    // by the share reflected, the dimmer colour.
    let dim = tone_map(in.colour.rgb * AMBIENT);
    let covers = opacity + (1.0 - opacity) * reflects;
    let colour = (shaded.rgb * opacity + dim * (covers - opacity)) / max(covers, 1.0e-4);
    let line = mix(covers, 1.0, shaded.a * LINE_OPACITY);
    let highlight = saturate(specular(normal, to_eye, GLASS_SHININESS) * GLASS_HIGHLIGHT * sunlit);
    return vec4<f32>(mix(colour, vec3<f32>(1.0), highlight), mix(line, 1.0, highlight));
}

// Translucent Plastic: milky. Light is scattered inside it, so it lightens
// what is behind it with a pale haze, its own colour lit softly from all
// round, and shows no highlight. `MILK` is how much of its colour is the
// haze and how much the lit face. The haze is the face's only: the line
// round each face stays the dark line every brick has, as opaque as glass's
// (the user: "Translucent Plastic is just less sheeny. Edges of bricks
// remain black lines").
const MILK = 0.45;

fn translucent_plastic(in: Lit, shaded: vec4<f32>) -> vec4<f32> {
    let haze = tone_map(mix(in.colour.rgb, vec3<f32>(1.0), 0.25) * (AMBIENT + 0.55));
    let colour = mix(mix(shaded.rgb, haze, MILK), shaded.rgb, shaded.a);
    let line = mix(1.0 - let_through(in), 1.0, shaded.a * LINE_OPACITY);
    return vec4<f32>(colour, line);
}
