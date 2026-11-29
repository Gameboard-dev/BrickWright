//! Each material's look, checked by its pictures, drawn with no window.
//! These tests need a graphics card.

mod common;

use brickwright_core::brick::{GLOW, PLASTIC};
use brickwright_core::faces::seen;
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::{Camera, Gpu, Offscreen, Renderer};
use common::*;

/// A renderer holding `bricks`.
fn holding(gpu: &Gpu, bricks: &[Brick]) -> Renderer {
    let mut renderer = Renderer::new(gpu, Offscreen::FORMAT);
    renderer.set_bricks(gpu, 0, bricks, &seen(bricks), Mat4::IDENTITY);
    renderer
}

/// A cube 10 across standing on a grey floor, with a slab high over it on
/// the sun's side whose shadow falls over half of the cube's top: x below
/// about 0 is in shadow, x above it in the sun.
fn shadowed(cube_of: impl Fn(Brick) -> Brick) -> Vec<Brick> {
    let floor = cube([-60, -60, 0], [120, 120, 1], [120, 120, 125]);
    let roof = cube([3, -20, 30], [6, 16, 2], [120, 120, 125]);
    vec![floor, roof, cube_of(cube([-5, -5, 1], [10, 10, 10], [40, 200, 90]))]
}

/// Seen from the side away from the slab, so that the cube's top and two
/// of its sides show.
fn beside() -> Camera {
    Camera::orbit(Vec3::new(0.0, 0.0, 6.0), 2.3, 0.5, 60.0)
}

/// Points on the cube: on its top in shadow and in the sun, on its two
/// sides that are seen, and on the top a fifth of a microbrick from an
/// edge, where the line round a face is drawn.
const IN_SHADOW: Vec3 = Vec3::new(-3.0, 0.0, 11.0);
const IN_SUN: Vec3 = Vec3::new(3.0, 0.0, 11.0);
const SIDES: [Vec3; 2] = [Vec3::new(-5.0, 0.0, 6.0), Vec3::new(0.0, 5.0, 6.0)];
const NEAR_EDGE: Vec3 = Vec3::new(-4.8, 2.0, 11.0);

/// A glowing face shows its own colour wherever it is and however it
/// faces: in the sun and in shadow, on top and on its sides, and on the
/// line round the face as in its middle. Plastic, in the same place,
/// differs at each of those points, which shows that the points are where
/// the test means them to be.
#[test]
fn a_glowing_face_is_its_own_colour_in_sun_and_shadow_and_on_every_side() {
    let gpu = gpu();
    let camera = beside();
    let points = [IN_SHADOW, IN_SUN, SIDES[0], SIDES[1], NEAR_EDGE];
    let colours = |material, intensity| {
        let bricks = shadowed(|brick| made_of(brick, material, intensity));
        let mut renderer = holding(&gpu, &bricks);
        // The halo adds light near the face's edges; without it, the
        // face's own colour shows alone.
        renderer.halo = false;
        let picture = draw(&gpu, &mut renderer, &camera);
        points.map(|point| colour_at(&picture, &camera, point))
    };
    let plastic = colours(PLASTIC, 0);
    let darker = |a: [u8; 3], b: [u8; 3]| brightness(a) + 30 < brightness(b);
    assert!(darker(plastic[0], plastic[1]), "plastic is darker in shadow: {plastic:?}");
    assert!(darker(plastic[4], plastic[1]), "plastic has its line near the edge: {plastic:?}");
    assert!(darker(plastic[2], plastic[1]), "plastic's side is darker: {plastic:?}");
    for intensity in [0, 1, 5, 10] {
        let glow = colours(GLOW, intensity);
        for (point, colour) in points.iter().zip(glow) {
            assert!(apart(colour, glow[1]) <= 2, "glow {intensity} at {point}: {glow:?}");
        }
    }
}

/// A white brick glows as the game's does: a flat pale grey at 0, about
/// 206 of 255 in each channel, and flat white at 5 (the user's screenshots
/// of a white sphere in the game, 2026-11-29).
#[test]
fn a_white_brick_glows_as_in_the_game() {
    let gpu = gpu();
    let camera = beside();
    let white = |intensity| {
        let bricks = shadowed(|brick| {
            made_of(Brick { colour: [255, 255, 255, 255], ..brick }, GLOW, intensity)
        });
        let mut renderer = holding(&gpu, &bricks);
        renderer.halo = false;
        let picture = draw(&gpu, &mut renderer, &camera);
        colour_at(&picture, &camera, IN_SUN)
    };
    let (dim, bright) = (white(0), white(5));
    assert!(dim.iter().all(|c| c.abs_diff(206) <= 6), "glow 0: {dim:?}");
    assert!(bright.iter().all(|&c| c >= 250), "glow 5: {bright:?}");
}

/// The higher the slider, the brighter the face.
#[test]
fn a_brick_glows_brighter_the_higher_its_slider() {
    let gpu = gpu();
    let camera = beside();
    let mut last = 0;
    for intensity in [0, 1, 5, 10] {
        let bricks = shadowed(|brick| made_of(brick, GLOW, intensity));
        let picture = draw(&gpu, &mut holding(&gpu, &bricks), &camera);
        let now = brightness(colour_at(&picture, &camera, IN_SUN));
        assert!(now > last, "glow {intensity}: {now}, after {last}");
        last = now;
    }
}

/// The halo spreads a glowing brick's light over the pixels round it, and
/// over nothing else: a picture with no glowing brick is the same with it
/// and without it, and the picture stays opaque.
#[test]
fn the_halo_lights_round_a_glowing_brick_and_nothing_else() {
    let gpu = gpu();
    let camera = beside();
    let picture = |material, halo| {
        let bricks = shadowed(|brick| made_of(brick, material, 10));
        let mut renderer = holding(&gpu, &bricks);
        renderer.halo = halo;
        draw(&gpu, &mut renderer, &camera)
    };
    assert!(picture(PLASTIC, true) == picture(PLASTIC, false), "plastic has no halo");
    let (with, without) = (picture(GLOW, true), picture(GLOW, false));
    // On the floor just past the cube's foot, and far from it.
    let near = Vec3::new(-7.0, 7.0, 1.0);
    let far = Vec3::new(40.0, -40.0, 1.0);
    let lit = |picture: &[u8], at| brightness(colour_at(picture, &camera, at));
    assert!(
        lit(&with, near) > lit(&without, near) + 20,
        "{} {}",
        lit(&with, near),
        lit(&without, near)
    );
    assert!(lit(&with, far).abs_diff(lit(&without, far)) <= 3, "far off, no halo");
    assert!(with.chunks(4).all(|pixel| pixel[3] == 255), "the picture is opaque");
}
