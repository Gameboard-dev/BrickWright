//! Each material's look, checked by its pictures, drawn with no window.
//! These tests need a graphics card.

mod common;

use brickwright_core::brick::{GLOW, METALLIC, PLASTIC};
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

/// A mirror floor, white, with a red cube standing on it at `at`, seen
/// from above and in front: where the floor mirrors the cube's middle.
fn mirror_floor(intensity: u8, at: [i32; 2]) -> Vec<Brick> {
    let floor = made_of(cube([-80, -80, 0], [160, 160, 1], [230, 230, 230]), METALLIC, intensity);
    vec![floor, cube([at[0], at[1], 1], [10, 10, 10], [220, 20, 20])]
}

/// Looking at the cube's place from the side, low, so that its mirror
/// image lies on the floor in front of it.
fn before_the_mirror() -> Camera {
    Camera::orbit(Vec3::new(0.0, 0.0, 4.0), -1.4, 0.35, 70.0)
}

/// Where the floor shows the mirror image of the cube's middle: the point
/// as far under the floor's top as the middle is over it.
const MIRRORED: Vec3 = Vec3::new(0.0, 0.0, -3.0);

fn reddish(rgb: [u8; 3]) -> bool {
    rgb[0] as u32 > rgb[1] as u32 + 60 && rgb[0] as u32 > rgb[2] as u32 + 60
}

/// A metal floor at 0 mirrors a red cube where its reflection falls, and
/// not once the cube is moved away; at 10 it reflects no picture at all.
/// The same on Windows' software renderer, which takes fewer steps.
#[test]
fn a_mirror_floor_reflects_a_red_cube_where_its_reflection_falls() {
    let mut cards = vec![gpu()];
    #[cfg(windows)]
    cards.push(software());
    let camera = before_the_mirror();
    for gpu in &cards {
        let seen = |intensity, at| {
            let picture = draw(gpu, &mut holding(gpu, &mirror_floor(intensity, at)), &camera);
            colour_at(&picture, &camera, MIRRORED)
        };
        let mirrored = seen(0, [-5, -5]);
        assert!(reddish(mirrored), "{}: the floor mirrors the cube: {mirrored:?}", gpu.name);
        let moved = seen(0, [40, 50]);
        assert!(!reddish(moved), "{}: moved away: {moved:?}", gpu.name);
        let rough = seen(10, [-5, -5]);
        assert!(!reddish(rough), "{}: metal at 10 reflects nothing: {rough:?}", gpu.name);
    }
}

/// Plastic beside metal is drawn as it is beside plastic: the passes that
/// draw the reflections copy every other pixel as it was. (The other cube
/// is there in both, since the shadow map is fitted to every brick.)
#[test]
fn plastic_beside_metal_is_unchanged() {
    let gpu = gpu();
    let camera = Camera::orbit(Vec3::ZERO, 0.6, 0.5, 90.0);
    let plastic = cube([-5, -5, -5], [10, 10, 10], [40, 160, 220]);
    let other = cube([30, -40, -5], [10, 10, 10], [200, 200, 200]);
    let metal = made_of(other, METALLIC, 0);
    let mut alone = holding(&gpu, &[plastic]);
    alone.set_bricks(&gpu, 1, &[other], &seen(&[other]), Mat4::IDENTITY);
    let mut beside = holding(&gpu, &[plastic]);
    beside.set_bricks(&gpu, 1, &[metal], &seen(&[metal]), Mat4::IDENTITY);
    let (alone, beside) = (draw(&gpu, &mut alone, &camera), draw(&gpu, &mut beside, &camera));
    // Round the plastic cube's middle, away from the metal one and from
    // where its shadow could fall.
    let (cx, cy) = seen_at(&camera, Vec3::ZERO);
    for y in cy - 15..cy + 15 {
        for x in cx - 15..cx + 15 {
            assert_eq!(pixel(&alone, x, y), pixel(&beside, x, y), "at {x}, {y}");
        }
    }
    assert!(alone != beside, "the metal cube is drawn");
}
